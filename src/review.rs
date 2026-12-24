//! The human decision. The prepared values are never overwritten: decisions are
//! an overlay, derived values are recomputed from it, and nothing can be
//! exported without a signature that still matches documents and values.

use crate::docs::{documents_hash, hex, load_task, Source};
use crate::prepare::{
    date_of, is_placeholder, money, parse_cents, valid_date, Field, FieldState, Preparation,
};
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
    /// What the person saw. The decision is void if it gets any different.
    pub seen_state: FieldState,
    pub seen_notes: Vec<String>,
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
    /// Time spent working on this task, with long gaps capped.
    #[serde(default)]
    pub active_seconds: u64,
    #[serde(default)]
    pub touched_at: u64,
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

const IDLE_CAP_SECONDS: u64 = 120;

impl Review {
    /// Opening a task restarts the clock; each action adds the time since.
    pub fn touch(&mut self, now: u64, opening: bool) {
        if self.opened_at.is_none() {
            self.opened_at = Some(now);
        } else if !opening {
            self.active_seconds += now.saturating_sub(self.touched_at).min(IDLE_CAP_SECONDS);
        }
        self.touched_at = now;
    }
}

pub const DERIVED: [&str; 1] = ["total"];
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
                if d.action == Action::Correct && e.correctable {
                    e.field.value = d.new_value.clone();
                    e.human_provided = true;
                    // N4: a typed value is never "checked" against a document.
                    e.field.state = e
                        .field
                        .state
                        .clamp(FieldState::Uncertain, FieldState::Divergent);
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
            .filter(|d| {
                d.new_value == e.field.value
                    && e.field.state <= d.seen_state
                    && (e.field.state == FieldState::Checked
                        || e.field.notes.iter().all(|n| d.seen_notes.contains(n)))
            })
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

    if human(fields, "quantity_performed")
        || human(fields, "quantity_authorized")
        || human(fields, "service_dates")
    {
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
    }
    if human(fields, "quantity_performed") || human(fields, "service_dates") {
        let listed = dates_in(&value(fields, "service_dates").unwrap_or_default());
        if number(fields, "quantity_performed") != Some(listed.len() as u32) {
            for key in ["quantity_performed", "service_dates"] {
                flag(
                    fields,
                    key,
                    "R6",
                    FieldState::Divergent,
                    format!("Quantity and {} service dates disagree.", listed.len()),
                );
            }
        }
        let proven = prep
            .field("service_dates")
            .map_or_else(Vec::new, |f| dates_in(&f.value));
        if listed != proven {
            for key in ["quantity_performed", "service_dates"] {
                flag(
                    fields,
                    key,
                    "R6",
                    FieldState::Divergent,
                    format!(
                        "Differs from the {} sessions that can be proven.",
                        proven.len()
                    ),
                );
            }
        }
    }
    if human(fields, "authorization_valid_until") || human(fields, "service_dates") {
        let until = value(fields, "authorization_valid_until").unwrap_or_default();
        let dates = dates_in(&value(fields, "service_dates").unwrap_or_default());
        if dates.iter().any(|d| *d > until) {
            flag(
                fields,
                "authorization_valid_until",
                "R4",
                FieldState::Divergent,
                "A session falls after the authorization end date.".into(),
            );
        }
    }
    if human(fields, "service_dates") {
        let mut dates = dates_in(&value(fields, "service_dates").unwrap_or_default());
        let listed = dates.len();
        dates.dedup();
        if dates.len() != listed {
            flag(
                fields,
                "service_dates",
                "R7",
                FieldState::Uncertain,
                "Two sessions on one day: confirm the plan allows it.".into(),
            );
        }
        for key in ["card_number", "authorization_code", "unit_price"] {
            flag(
                fields,
                key,
                "R4",
                FieldState::Uncertain,
                "Service dates were changed: validity was not rechecked for them.".into(),
            );
        }
    }
    if human(fields, "authorization_date") || human(fields, "service_dates") {
        let on = value(fields, "authorization_date").unwrap_or_default();
        let dates = dates_in(&value(fields, "service_dates").unwrap_or_default());
        if dates.iter().any(|d| *d < on) {
            flag(
                fields,
                "authorization_date",
                "R4",
                FieldState::Divergent,
                "A session happened before this authorization date.".into(),
            );
        }
    }
    // A changed code or operator voids what was looked up with the old one.
    if human(fields, "procedure_code") {
        for key in ["procedure_name", "unit_price"] {
            if let Some(e) = fields.iter_mut().find(|e| e.field.key == key) {
                if !e.human_provided {
                    e.field.value.clear();
                    e.field.flag(
                        "R5",
                        FieldState::Pending,
                        "The procedure code was changed. Fill this from the price table.",
                    );
                }
            }
        }
    }
    if human(fields, "operator") && !human(fields, "unit_price") {
        flag(
            fields,
            "unit_price",
            "R9",
            FieldState::Divergent,
            "The operator was changed. Check this price belongs to it.".into(),
        );
    }
    if human(fields, "quantity_performed")
        || human(fields, "unit_price")
        || human(fields, "procedure_code")
    {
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
    let inputs = ["quantity_performed", "unit_price"];
    let states = inputs.iter().filter_map(|k| get(fields, k));
    let worst = states.map(|e| e.field.state).max();
    let voided = get(fields, "unit_price").is_some_and(|e| e.field.value.is_empty());
    if let (Some(worst), Some(total)) = (worst, fields.iter_mut().find(|e| e.field.key == "total"))
    {
        if voided {
            total.field.value.clear();
        }
        total.field.state = total.field.state.max(worst);
    }
}

fn dates_in(value: &str) -> Vec<String> {
    let mut dates: Vec<String> = value
        .split(',')
        .map(|d| d.trim().to_string())
        .filter(|d| !d.is_empty())
        .collect();
    dates.sort();
    dates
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
        "unit_price" => parse_cents(value).is_some_and(|c| c > 0) && !value.starts_with("BRL"),
        "authorization_date" | "authorization_valid_until" => valid_date(value),
        "service_dates" => value.split(',').all(|d| valid_date(d.trim())),
        _ => !is_placeholder(value),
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
    let mut fields = effective(prep, &task.review);
    let mut corrected = get(&fields, key).is_some_and(|e| e.human_provided);
    // Rejecting a corrected field rejects the field, not just the correction.
    if corrected && action == Action::Reject {
        let mut without = task.review.clone();
        without.decisions.remove(key);
        fields = effective(prep, &without);
        corrected = false;
    }
    let current = get(&fields, key).ok_or("Unknown field.")?;
    let earlier = task
        .review
        .decisions
        .get(key)
        .filter(|d| corrected && d.action == Action::Correct)
        .map(|d| d.reason.clone())
        .unwrap_or_default();
    let (new_value, reason) = match action {
        Action::Approve => {
            if current.field.value.is_empty() {
                return Err("A pending field cannot be approved. Correct it or reject it.".into());
            }
            let reason = if !reason.trim().is_empty() {
                text(reason, "A reason")?
            } else if current.field.state == FieldState::Divergent {
                return Err("A reason to approve over a divergence is required.".into());
            } else if !earlier.is_empty() {
                earlier.clone()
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
    let (seen_state, seen_notes) = (current.field.state, current.field.notes.clone());
    // A correction changes the field itself: remember how it looks afterwards.
    let old_value = prep.field(key).map(|f| f.value.clone()).unwrap_or_default();
    let replaces_correction = task
        .review
        .decisions
        .get(key)
        .is_some_and(|d| d.action == Action::Correct);
    if action == Action::Correct || (action == Action::Reject && replaces_correction) {
        forget_dependents(&mut task.review, key);
    }
    // Approving a corrected value keeps it a correction.
    let action = if corrected && !DERIVED.contains(&key) && action == Action::Approve {
        Action::Correct
    } else {
        action
    };
    task.review.decisions.insert(
        key.to_string(),
        Decision {
            action,
            old_value,
            new_value,
            reason,
            at: now,
            seen_state,
            seen_notes,
        },
    );
    if action == Action::Correct {
        let prep = task.preparation.as_ref().ok_or("Not prepared.")?;
        let after = effective(prep, &task.review);
        if let (Some(e), Some(d)) = (get(&after, key), task.review.decisions.get_mut(key)) {
            d.seen_state = e.field.state;
            d.seen_notes = e.field.notes.clone();
        }
    }
    Ok(())
}

fn forget_dependents(review: &mut Review, key: &str) {
    let dependents: &[&str] = match key {
        "procedure_code" => &["procedure_name", "unit_price", "total"],
        "operator" => &["unit_price", "total"],
        _ => &[],
    };
    for d in dependents {
        review.decisions.remove(*d);
    }
}

pub fn undo(task: &mut Task, key: &str) -> Result<(), String> {
    open_for_review(task)?;
    if task.review.decisions.remove(key).is_some() {
        forget_dependents(&mut task.review, key);
    }
    Ok(())
}

/// Approves only the undecided fields whose state is checked.
pub fn approve_checked(task: &mut Task, now: u64) -> Result<usize, String> {
    let prep = open_for_review(task)?;
    opened(task)?;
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

fn opened(task: &Task) -> Result<(), String> {
    task.review
        .opened_at
        .map(|_| ())
        .ok_or_else(|| "Open the task and review it first.".into())
}

/// An integrity check over documents, values, decisions and signer.
/// It is unkeyed: it is not a digital signature.
fn values_hash(prep: &Preparation, review: &Review, signer: &str, role: &str) -> String {
    let values: Vec<(String, String)> = effective(prep, review)
        .into_iter()
        .map(|e| (e.field.key, e.field.value))
        .collect();
    let mut h = Sha256::new();
    h.update(prep.docs_hash.as_bytes());
    h.update(serde_json::to_vec(&values).unwrap_or_default());
    h.update(serde_json::to_vec(&(&review.decisions, signer, role)).unwrap_or_default());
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
    opened(task)?;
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
    let fields = effective(prep, &task.review);
    let count: Option<usize> =
        get(&fields, "quantity_performed").and_then(|e| e.field.value.parse().ok());
    let dates = get(&fields, "service_dates").map(|e| dates_in(&e.field.value));
    if count.is_none() || count != dates.as_ref().map(Vec::len) {
        return Err("Quantity and service dates disagree. Correct one of them.".into());
    }
    let price = get(&fields, "unit_price").and_then(|e| parse_cents(&e.field.value));
    let total = get(&fields, "total").and_then(|e| parse_cents(&e.field.value));
    if price.zip(count).map(|(p, c)| p * c as i64) != total {
        return Err("Total does not equal quantity times price.".into());
    }
    let today = date_of(now);
    if dates.iter().flatten().any(|d| *d > today) {
        return Err("A service date is in the future.".into());
    }
    documents_unchanged(task)?;
    let prep = task.preparation.as_ref().ok_or("Not prepared.")?;
    let hash = values_hash(prep, &task.review, &signer, &role);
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
    if values_hash(prep, &task.review, &signature.signer, &signature.role) != signature.hash {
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
                "state": e.field.state,
                "notes": e.field.notes,
                "reason": e.decision.map(|d| d.reason).unwrap_or_default(),
                "sources": e.field.sources,
            })
        })
        .collect();
    Ok(serde_json::json!({
        "task": task.meta.id,
        "synthetic_data": task.meta.synthetic,
        "input_flags": prep.flags,
        "sent_to_anyone": false,
        "signature": signature,
        "fields": fields,
    }))
}
