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
    /// Active time until signature or rejection; long gaps count as 2 minutes.
    pub review_seconds: Option<u64>,
    /// Wall clock from first opening, so idle time is never hidden.
    pub elapsed_seconds: Option<u64>,
    /// Negative when reviewing cost more than doing it by hand.
    pub saved_cents: Option<i64>,
    pub prepared_fields: usize,
    pub corrected_fields: usize,
    pub rejected_fields: usize,
    pub false_ok: usize,
}

pub fn account(task: &Task) -> Account {
    let finished = matches!(task.state, TaskState::Signed | TaskState::Rejected);
    let review_seconds = finished.then_some(task.review.active_seconds);
    let end = task.review.signature.as_ref().map(|s| s.at).or(task
        .review
        .rejection
        .as_ref()
        .map(|r| r.at));
    let elapsed_seconds = end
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
        elapsed_seconds,
        saved_cents,
        prepared_fields: task.preparation.as_ref().map_or(0, |p| {
            p.fields.iter().filter(|f| !f.value.is_empty()).count()
        }),
        corrected_fields: found.iter().filter(|c| c.corrected.is_some()).count(),
        rejected_fields: found.iter().filter(|c| c.corrected.is_none()).count(),
        false_ok: found.iter().filter(|c| c.was_false_ok()).count(),
    }
}
