//! Every correction and field rejection becomes a case. A new extractor version
//! must not show any of those wrong values as checked.

use crate::docs::Document;
use crate::prepare::{prepare, FieldState};
use crate::review::{effective, Action};
use crate::store::Task;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Case {
    pub id: String,
    pub docs: Vec<Document>,
    pub field: String,
    pub proposed: String,
    pub proposed_state: FieldState,
    /// None when the human rejected the value without giving another.
    pub corrected: Option<String>,
    pub reason: String,
}

impl Case {
    /// The human had to fix something the agent showed as checked.
    pub fn was_false_ok(&self) -> bool {
        self.proposed_state == FieldState::Checked
    }

    /// Passes unless the extractor shows a value the human refused as checked.
    pub fn passes(&self) -> bool {
        prepare(&self.docs).field(&self.field).is_some_and(|f| {
            f.state != FieldState::Checked || Some(&f.value) == self.corrected.as_ref()
        })
    }
}

/// Cases from a task whose review is finished.
pub fn cases(task: &Task) -> Vec<Case> {
    let Some(prep) = &task.preparation else {
        return Vec::new();
    };
    effective(prep, &task.review)
        .into_iter()
        .filter_map(|e| {
            let d = e.decision?;
            let original = prep.field(&e.field.key)?;
            let corrected = match d.action {
                Action::Correct if d.new_value != original.value => Some(d.new_value),
                Action::Reject => None,
                _ => return None,
            };
            Some(Case {
                id: format!("{}-{}", task.meta.id, e.field.key),
                docs: task.docs.clone(),
                field: e.field.key,
                proposed: original.value.clone(),
                proposed_state: original.state,
                corrected,
                reason: d.reason,
            })
        })
        .collect()
}

/// Adds or replaces cases by id, atomically, so a retry never duplicates.
pub fn upsert(path: &Path, cases: &[Case]) -> io::Result<()> {
    if cases.is_empty() {
        return Ok(());
    }
    let mut all = load(path)?;
    all.retain(|old| !cases.iter().any(|new| new.id == old.id));
    all.extend_from_slice(cases);
    let mut text = String::new();
    for case in &all {
        text.push_str(&serde_json::to_string(case)?);
        text.push('\n');
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(tmp, path)
}

pub fn load(path: &Path) -> io::Result<Vec<Case>> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map_err(io::Error::from))
        .collect()
}
