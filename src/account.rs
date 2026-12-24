//! The open account per task. Assumptions are guesses to be measured in a pilot.

use crate::evals::cases;
use crate::store::{Task, TaskState};
use serde::Serialize;

pub const HAND_SECONDS: u64 = 8 * 60;
pub const CLERK_CENTS_PER_HOUR: i64 = 2500;
pub const COMPUTE_CENTS: i64 = 0;
pub const SETUP_SECONDS: u64 = 0;

#[derive(Serialize)]
pub struct Account {
    pub hand_seconds: u64,
    pub clerk_cents_per_hour: i64,
    pub compute_cents: i64,
    pub setup_seconds: u64,
    /// From first opening to signature or rejection, idle time included.
    pub review_seconds: Option<u64>,
    /// Negative when reviewing cost more than doing it by hand.
    pub saved_cents: Option<i64>,
    pub prepared_fields: usize,
    pub corrected_fields: usize,
    pub false_ok: usize,
}

pub fn account(task: &Task) -> Account {
    let end = match task.state {
        TaskState::Signed => task.review.signature.as_ref().map(|s| s.at),
        TaskState::Rejected => task.review.rejection.as_ref().map(|r| r.at),
        _ => None,
    };
    let review_seconds = end
        .zip(task.review.opened_at)
        .map(|(end, start)| end.saturating_sub(start));
    // A rejected guide saves nothing: the work still has to be done by hand.
    let saved_cents = review_seconds.map(|r| {
        let hand = if task.state == TaskState::Signed {
            HAND_SECONDS as i64
        } else {
            0
        };
        (hand - r as i64 - SETUP_SECONDS as i64) * CLERK_CENTS_PER_HOUR / 3600 - COMPUTE_CENTS
    });
    let found = cases(task);
    Account {
        hand_seconds: HAND_SECONDS,
        clerk_cents_per_hour: CLERK_CENTS_PER_HOUR,
        compute_cents: COMPUTE_CENTS,
        setup_seconds: SETUP_SECONDS,
        review_seconds,
        saved_cents,
        prepared_fields: task.preparation.as_ref().map_or(0, |p| {
            p.fields.iter().filter(|f| !f.value.is_empty()).count()
        }),
        corrected_fields: found.len(),
        false_ok: found.iter().filter(|c| c.was_false_ok()).count(),
    }
}
