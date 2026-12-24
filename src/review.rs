//! The human decision. The prepared values are never overwritten: decisions are
//! an overlay, derived values are recomputed from it, and nothing can be
//! exported without a signature that still matches documents and values.

use crate::docs::{documents_hash, hex, load_task, Source};
use crate::prepare::{money, parse_cents, valid_date, Field, FieldState, Preparation};
use crate::store::{Task, TaskState};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Approve,
    Correct,
    Reject,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Decision {
    pub action: Action,
    pub old_value: String,
    pub new_value: String,
    pub reason: String,
    pub at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Signature {
    pub signer: String,
    pub role: String,
    pub at: u64,
    pub hash: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rejection {
    pub signer: String,
    pub role: String,
    pub reason: String,
    pub at: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Review {
    pub opened_at: Option<u64>,
    pub decisions: BTreeMap<String, Decision>,
    pub signature: Option<Signature>,
    pub rejection: Option<Rejection>,
}

/// A prepared field with the human decisions applied.
#[derive(Clone, Debug, Serialize)]
pub struct Effective {
    #[serde(flatten)]
    pub field: Field,
    pub human_provided: bool,
    pub decision: Option<Decision>,
    pub correctable: bool,
}

pub const DERIVED: [&str; 2] = ["total", "service_dates"];
const MAX_TEXT: usize = 200;

pub fn effective(prep: &Preparation, review: &Review) -> Vec<Effective> {
    let mut out: Vec<Effective> = prep
        .fields
        .iter()
        .map(|f| {
            let mut e = Effective {
                field: f.clone(),
                human_provided: false,
                decision: None,
                correctable: !DERIVED.contains(&f.key.as_str()),
            };
            if let Some(d) = review.decisions.get(&f.key) {
                if d.action == Action::Correct {
                    e.field.value = d.new_value.clone();
                    e.human_provided = true;
                }
            }
            e
        })
        .collect();
    recheck(prep, &mut out);
    for e in &mut out {
        // An approval or rejection only holds for the value it was given for.
        e.decision = review
            .decisions
            .get(&e.field.key)
            .filter(|d| d.new_value == e.field.value)
            .cloned();
    }
    out
}

fn get<'a>(fields: &'a [Effective], key: &str) -> Option<&'a Effective> {
    fields.iter().find(|e| e.field.key == key)
}

fn flag(fields: &mut [Effective], key: &str, rule: &str, state: FieldState, note: String) {
    if let Some(e) = fields.iter_mut().find(|e| e.field.key == key) {
        e.field.flag(rule, state, note);
    }
}

/// Reruns the cross-checks that depend on human-provided values.
fn recheck(prep: &Preparation, fields: &mut [Effective]) {
    let human = |f: &[Effective], k: &str| get(f, k).is_some_and(|e| e.human_provided);
    let value = |f: &[Effective], k: &str| get(f, k).map(|e| e.field.value.clone());
    let number = |f: &[Effective], k: &str| value(f, k).and_then(|v| v.parse::<u32>().ok());

    if human(fields, "quantity_performed") || human(fields, "quantity_authorized") {
        let performed = number(fields, "quantity_performed");
        let authorized = number(fields, "quantity_authorized");
        match (performed, authorized, prep.billed) {
            (Some(p), Some(a), Some(b)) if p.saturating_add(b) > a => flag(
                fields,
                "quantity_performed",
                "R8",
                FieldState::Divergent,
                format!("{p} performed + {b} already billed exceeds {a} authorized."),
            ),
            (Some(_), Some(_), Some(_)) => {}
            _ => flag(
                fields,
                "quantity_performed",
                "R8",
                FieldState::Uncertain,
                "Authorization balance cannot be verified.".into(),
            ),
        }
        let proven = prep.field("service_dates").map_or(0, |f| {
            f.value.split(", ").filter(|d| !d.is_empty()).count() as u32
        });
        if human(fields, "quantity_performed") && performed != Some(proven) {
            flag(
                fields,
                "quantity_performed",
                "R6",
                FieldState::Divergent,
                format!("Differs from the {proven} sessions that can be proven."),
            );
        }
    }
    if human(fields, "authorization_valid_until") {
        let until = value(fields, "authorization_valid_until").unwrap_or_default();
        let dates = value(fields, "service_dates").unwrap_or_default();
        if dates.split(", ").any(|d| d > until.as_str()) {
            flag(
                fields,
                "authorization_valid_until",
                "R4",
                FieldState::Divergent,
                "A session falls after the corrected date.".into(),
            );
        }
    }
    if human(fields, "quantity_performed") || human(fields, "unit_price") {
        let count = number(fields, "quantity_performed");
        let price = value(fields, "unit_price").and_then(|v| parse_cents(&v));
        let inputs = ["quantity_performed", "unit_price"];
        let sources: Vec<Source> = inputs
            .iter()
            .filter_map(|k| get(fields, k))
            .flat_map(|e| e.field.sources.clone())
            .collect();
        let worst = inputs
            .iter()
            .filter_map(|k| get(fields, k))
            .map(|e| e.field.state)
            .max()
            .unwrap_or(FieldState::Pending);
        if let Some(total) = fields.iter_mut().find(|e| e.field.key == "total") {
            total.human_provided = true;
            total.field.sources = sources;
            total.field.sources.dedup();
            match (count, price) {
                (Some(c), Some(p)) => {
                    total.field.value = money(p * i64::from(c));
                    total.field.notes = vec![format!(
                        "{c} x BRL {}, using a human-provided value.",
                        money(p)
                    )];
                    // Never shown as checked from a document.
                    total.field.state = worst.clamp(FieldState::Uncertain, FieldState::Divergent);
                }
                _ => {
                    total.field.value.clear();
                    total.field.state = FieldState::Pending;
                }
            }
        }
    }
}

fn text(value: &str, what: &str) -> Result<String, String> {
    let v = value.trim();
    if v.is_empty() {
        return Err(format!("{what} is required."));
    }
    if v.chars().count() > MAX_TEXT || v.chars().any(char::is_control) {
        return Err(format!("{what} is too long or has control characters."));
    }
    Ok(v.to_string())
}

fn validate(key: &str, value: &str) -> Result<(), String> {
    let ok = match key {
        "quantity_authorized" | "quantity_performed" => {
            value.parse::<u32>().is_ok_and(|n| (1..=999).contains(&n))
        }
        "unit_price" => parse_cents(value).is_some() && !value.starts_with("BRL"),
        "authorization_date" | "authorization_valid_until" => valid_date(value),
        _ => true,
    };
    ok.then_some(())
        .ok_or_else(|| format!("\"{value}\" is not a valid value for this field."))
}

fn open_for_review(task: &Task) -> Result<&Preparation, String> {
    if task.state != TaskState::Prepared {
        return Err("This task is not open for review.".into());
    }
    task.preparation
        .as_ref()
        .ok_or_else(|| "This task has not been prepared.".into())
}

/// Approve, correct or reject one field.
pub fn decide(
    task: &mut Task,
    key: &str,
    action: Action,
    value: &str,
    reason: &str,
    now: u64,
) -> Result<(), String> {
    let prep = open_for_review(task)?;
    let fields = effective(prep, &task.review);
    let current = get(&fields, key).ok_or("Unknown field.")?;
    let (new_value, reason) = match action {
        Action::Approve => {
            if current.field.value.is_empty() {
                return Err("A pending field cannot be approved. Correct it or reject it.".into());
            }
            let reason = if current.field.state == FieldState::Divergent {
                text(reason, "A reason to approve over a divergence")?
            } else {
                String::new()
            };
            (current.field.value.clone(), reason)
        }
        Action::Correct => {
            if !current.correctable {
                return Err("This value is derived. Correct its inputs instead.".into());
            }
            let value = text(value, "A new value")?;
            validate(key, &value)?;
            (value, text(reason, "A reason")?)
        }
        Action::Reject => (current.field.value.clone(), text(reason, "A reason")?),
    };
    let old_value = prep.field(key).map(|f| f.value.clone()).unwrap_or_default();
    task.review.decisions.insert(
        key.to_string(),
        Decision {
            action,
            old_value,
            new_value,
            reason,
            at: now,
        },
    );
    Ok(())
}

pub fn undo(task: &mut Task, key: &str) -> Result<(), String> {
    open_for_review(task)?;
    task.review.decisions.remove(key);
    Ok(())
}

/// Approves only the undecided fields whose state is checked.
pub fn approve_checked(task: &mut Task, now: u64) -> Result<usize, String> {
    let prep = open_for_review(task)?;
    let keys: Vec<String> = effective(prep, &task.review)
        .into_iter()
        .filter(|e| e.field.state == FieldState::Checked && e.decision.is_none())
        .map(|e| e.field.key)
        .collect();
    for key in &keys {
        decide(task, key, Action::Approve, "", "", now)?;
    }
    Ok(keys.len())
}

fn values_hash(prep: &Preparation, review: &Review) -> String {
    let values: Vec<(String, String)> = effective(prep, review)
        .into_iter()
        .map(|e| (e.field.key, e.field.value))
        .collect();
    let mut h = Sha256::new();
    h.update(prep.docs_hash.as_bytes());
    h.update(serde_json::to_vec(&values).unwrap_or_default());
    hex(&h.finalize())
}

/// The documents on disk and in state must still be the ones that were prepared.
fn documents_unchanged(task: &Task) -> Result<(), String> {
    let prep = task.preparation.as_ref().ok_or("Not prepared.")?;
    let on_disk = load_task(&task.source_dir)
        .map_err(|_| "The source documents can no longer be read.")?
        .1;
    if documents_hash(&on_disk) != prep.docs_hash || documents_hash(&task.docs) != prep.docs_hash {
        return Err(
            "The source documents changed after preparation. Signing and export are blocked."
                .into(),
        );
    }
    Ok(())
}

pub fn sign(
    task: &mut Task,
    signer: &str,
    role: &str,
    accept: bool,
    now: u64,
) -> Result<(), String> {
    let prep = open_for_review(task)?;
    let signer = text(signer, "Your name")?;
    let role = text(role, "Your role")?;
    if !accept {
        return Err("Confirm that you take responsibility for this guide.".into());
    }
    let waiting: Vec<String> = effective(prep, &task.review)
        .iter()
        .filter(|e| {
            !e.decision
                .as_ref()
                .is_some_and(|d| d.action != Action::Reject)
        })
        .map(|e| e.field.label.clone())
        .collect();
    if !waiting.is_empty() {
        return Err(format!(
            "Still undecided or rejected: {}.",
            waiting.join(", ")
        ));
    }
    documents_unchanged(task)?;
    let prep = task.preparation.as_ref().ok_or("Not prepared.")?;
    let hash = values_hash(prep, &task.review);
    task.review.signature = Some(Signature {
        signer,
        role,
        at: now,
        hash,
    });
    task.state = TaskState::Signed;
    Ok(())
}

pub fn reject_task(
    task: &mut Task,
    signer: &str,
    role: &str,
    reason: &str,
    now: u64,
) -> Result<(), String> {
    open_for_review(task)?;
    task.review.rejection = Some(Rejection {
        signer: text(signer, "Your name")?,
        role: text(role, "Your role")?,
        reason: text(reason, "A reason")?,
        at: now,
    });
    task.state = TaskState::Rejected;
    Ok(())
}

/// A local file for the human to take elsewhere. The app sends nothing.
pub fn export(task: &Task) -> Result<serde_json::Value, String> {
    let signature = task
        .review
        .signature
        .as_ref()
        .filter(|_| task.state == TaskState::Signed)
        .ok_or("Nothing can leave without a recorded human signature.")?;
    documents_unchanged(task)?;
    let prep = task.preparation.as_ref().ok_or("Not prepared.")?;
    if values_hash(prep, &task.review) != signature.hash {
        return Err("Values changed after signing. The signature is void.".into());
    }
    let fields: Vec<_> = effective(prep, &task.review)
        .into_iter()
        .map(|e| {
            serde_json::json!({
                "key": e.field.key,
                "label": e.field.label,
                "value": e.field.value,
                "human_provided": e.human_provided,
                "reason": e.decision.map(|d| d.reason).unwrap_or_default(),
                "sources": e.field.sources,
            })
        })
        .collect();
    Ok(serde_json::json!({
        "task": task.meta.id,
        "synthetic_data": true,
        "sent_to_anyone": false,
        "signature": signature,
        "fields": fields,
    }))
}
