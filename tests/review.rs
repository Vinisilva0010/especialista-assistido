//! Nothing leaves without a human, and corrections become eval cases.

use assisted_specialist::evals::cases;
use assisted_specialist::prepare::FieldState;
use assisted_specialist::review::{self, Action};
use assisted_specialist::store::{Store, Task, TaskState};
use std::{fs, path::Path, path::PathBuf};

/// A private copy of one fixture, so tests may edit it.
fn task(name: &str, id: &str) -> Task {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("fixtures").join(id);
    fs::create_dir_all(&dir).unwrap();
    for entry in fs::read_dir(Path::new("fixtures/synthetic").join(id)).unwrap() {
        let path = entry.unwrap().path();
        fs::copy(&path, dir.join(path.file_name().unwrap())).unwrap();
    }
    let mut store = Store::open(&root.join("data"), &root.join("fixtures")).unwrap();
    while store.work_one().unwrap() {}
    let mut task = store.tasks.remove(0);
    task.review.touch(NOW, true);
    task
}

/// 2027-01-15, after every synthetic service date.
const NOW: u64 = 1_800_000_000;

fn sign(t: &mut Task) -> Result<(), String> {
    review::sign(t, "Test Signer", "Technical lead", true, NOW)
}

fn value(t: &Task, key: &str) -> (String, FieldState) {
    let fields = review::effective(t.preparation.as_ref().unwrap(), &t.review);
    let e = fields.into_iter().find(|e| e.field.key == key).unwrap();
    (e.field.value, e.field.state)
}

#[test]
fn nothing_can_be_exported_before_a_signature() {
    let mut t = task("export", "T-101");
    assert!(review::export(&t).is_err());
    assert!(
        sign(&mut t).is_err(),
        "undecided fields block the signature"
    );
    review::approve_checked(&mut t, 10).unwrap();
    assert!(review::export(&t).is_err());
    assert!(review::sign(&mut t, "Test Signer", "Lead", false, 11).is_err());
    assert!(review::sign(&mut t, " ", "Lead", true, 11).is_err());
    sign(&mut t).unwrap();
    let out = review::export(&t).unwrap();
    assert_eq!(out["sent_to_anyone"], false);
    assert!(review::undo(&mut t, "total").is_err(), "signed is final");
}

#[test]
fn a_rejected_field_or_task_never_leaves() {
    let mut t = task("reject", "T-101");
    review::approve_checked(&mut t, 10).unwrap();
    review::decide(&mut t, "total", Action::Reject, "", "wrong", 11).unwrap();
    assert!(sign(&mut t).is_err());
    review::reject_task(&mut t, "Test Signer", "Lead", "redo by hand", 12).unwrap();
    assert_eq!(t.state, TaskState::Rejected);
    assert!(review::export(&t).is_err());
}

#[test]
fn changed_documents_block_signature_and_export() {
    let mut t = task("tamper", "T-101");
    review::approve_checked(&mut t, 10).unwrap();
    sign(&mut t).unwrap();
    let card = t.source_dir.join("card.txt");
    let text = fs::read_to_string(&card)
        .unwrap()
        .replace("HZ-0001", "HZ-9999");
    fs::write(card, text).unwrap();
    assert!(review::export(&t).is_err());
}

#[test]
fn tampered_values_void_the_signature() {
    let mut t = task("void", "T-101");
    review::approve_checked(&mut t, 10).unwrap();
    sign(&mut t).unwrap();
    let d = t.review.decisions.get_mut("beneficiary").unwrap();
    d.action = Action::Correct;
    d.new_value = "Someone Else".into();
    assert!(review::export(&t).is_err());
}

#[test]
fn a_divergence_needs_a_reason_and_is_not_bulk_approved() {
    let mut t = task("diverge", "T-103");
    assert_eq!(review::approve_checked(&mut t, 10).unwrap(), 12);
    assert!(sign(&mut t).is_err());
    assert!(review::decide(&mut t, "quantity_performed", Action::Approve, "", "", 11).is_err());
    for key in ["quantity_performed", "service_dates", "total"] {
        review::decide(
            &mut t,
            key,
            Action::Approve,
            "",
            "Unsigned session left out",
            11,
        )
        .unwrap();
    }
    sign(&mut t).unwrap();
}

#[test]
fn a_correction_recomputes_the_total_and_reruns_the_balance() {
    let mut t = task("correct", "T-104");
    review::approve_checked(&mut t, 10).unwrap();
    assert!(review::decide(&mut t, "total", Action::Correct, "1.00", "x", 11).is_err());
    assert!(review::decide(
        &mut t,
        "quantity_performed",
        Action::Correct,
        "many",
        "x",
        11
    )
    .is_err());
    assert!(review::decide(&mut t, "quantity_performed", Action::Correct, "4", "", 11).is_err());
    review::decide(
        &mut t,
        "quantity_performed",
        Action::Correct,
        "4",
        "Only 4 left",
        11,
    )
    .unwrap();
    assert_eq!(value(&t, "total").0, "170.00");
    assert_ne!(value(&t, "total").1, FieldState::Checked);
    assert_eq!(value(&t, "quantity_performed").1, FieldState::Divergent);
    review::decide(
        &mut t,
        "quantity_performed",
        Action::Correct,
        "9",
        "typo",
        12,
    )
    .unwrap();
    let note = review::effective(t.preparation.as_ref().unwrap(), &t.review)
        .into_iter()
        .find(|e| e.field.key == "quantity_performed")
        .unwrap()
        .field
        .notes
        .join(" ");
    assert!(note.contains("exceeds 10 authorized"));
}

#[test]
fn an_old_total_approval_does_not_survive_a_correction() {
    let mut t = task("stale", "T-101");
    review::approve_checked(&mut t, 10).unwrap();
    review::decide(
        &mut t,
        "quantity_performed",
        Action::Correct,
        "7",
        "one was cancelled",
        11,
    )
    .unwrap();
    assert!(sign(&mut t).unwrap_err().contains("Total"));
}

#[test]
fn a_correction_of_a_checked_field_is_a_false_ok_eval_that_fails() {
    let mut t = task("eval", "T-101");
    review::approve_checked(&mut t, 10).unwrap();
    review::decide(
        &mut t,
        "beneficiary",
        Action::Correct,
        "Carla M. Souza",
        "plan spelling",
        11,
    )
    .unwrap();
    sign(&mut t).unwrap();
    let found = cases(&t);
    assert_eq!(found.len(), 1);
    assert!(found[0].was_false_ok());
    assert!(
        !found[0].passes(),
        "the extractor still shows it as checked"
    );
}

#[test]
fn a_correction_of_a_flagged_field_is_a_passing_regression_case() {
    let mut t = task("eval-flagged", "T-103");
    review::approve_checked(&mut t, 10).unwrap();
    review::decide(
        &mut t,
        "quantity_performed",
        Action::Correct,
        "8",
        "signed on paper",
        11,
    )
    .unwrap();
    let found = cases(&t);
    assert!(!found[0].was_false_ok() && found[0].passes());
}

fn correct(t: &mut Task, key: &str, new: &str) {
    review::decide(t, key, Action::Correct, new, "checked on paper", 11).unwrap();
}

fn decided(t: &Task, key: &str) -> bool {
    review::effective(t.preparation.as_ref().unwrap(), &t.review)
        .iter()
        .any(|e| e.field.key == key && e.decision.is_some())
}

#[test]
fn an_approval_does_not_survive_a_new_divergence() {
    let mut t = task("overbill", "T-101");
    review::approve_checked(&mut t, 10).unwrap();
    correct(&mut t, "quantity_authorized", "5");
    assert!(!decided(&t, "quantity_performed") && !decided(&t, "total"));
    assert_eq!(value(&t, "total").1, FieldState::Divergent);
    assert!(sign(&mut t).is_err());
}

#[test]
fn a_corrected_procedure_code_voids_name_price_and_total() {
    let mut t = task("code", "T-101");
    review::approve_checked(&mut t, 10).unwrap();
    correct(&mut t, "procedure_code", "50000560");
    for key in ["procedure_name", "unit_price", "total"] {
        assert_eq!(
            value(&t, key),
            (String::new(), FieldState::Pending),
            "{key}"
        );
    }
    correct(&mut t, "unit_price", "39.00");
    assert_eq!(value(&t, "total").0, "312.00");
}

#[test]
fn quantity_and_dates_must_agree_to_sign() {
    let mut t = task("dates", "T-101");
    review::approve_checked(&mut t, 10).unwrap();
    correct(&mut t, "quantity_performed", "7");
    for key in ["total", "service_dates"] {
        review::decide(&mut t, key, Action::Approve, "", "reason", 12).unwrap();
    }
    assert!(sign(&mut t).unwrap_err().contains("disagree"));
    let dates = value(&t, "service_dates").0.replace(", 2026-11-26", "");
    correct(&mut t, "service_dates", &dates);
    for key in ["quantity_performed", "total"] {
        review::decide(&mut t, key, Action::Approve, "", "one was cancelled", 13).unwrap();
    }
    sign(&mut t).unwrap();
}

#[test]
fn signing_needs_an_opened_task_and_an_unedited_signer() {
    let mut t = task("opened", "T-101");
    t.review.opened_at = None;
    assert!(review::approve_checked(&mut t, 10).is_err());
    assert!(sign(&mut t).is_err());
    t.review.touch(NOW, true);
    review::approve_checked(&mut t, 10).unwrap();
    sign(&mut t).unwrap();
    t.review.signature.as_mut().unwrap().signer = "Someone Else".into();
    assert!(review::export(&t).is_err());
}

#[test]
fn review_time_ignores_time_away_and_caps_long_gaps() {
    let mut r = review::Review::default();
    r.touch(100, true);
    r.touch(130, false);
    r.touch(5_000, true);
    r.touch(9_000, false);
    assert_eq!(r.active_seconds, 150);
}

#[test]
fn approving_a_corrected_value_keeps_the_correction() {
    let mut t = task("keep", "T-101");
    correct(&mut t, "beneficiary", "Carla M. Souza");
    review::decide(&mut t, "beneficiary", Action::Approve, "", "", 12).unwrap();
    assert_eq!(value(&t, "beneficiary").0, "Carla M. Souza");
    assert!(decided(&t, "beneficiary"));
    review::decide(&mut t, "beneficiary", Action::Reject, "", "unsure", 13).unwrap();
    assert_eq!(value(&t, "beneficiary").0, "Carla Mendes Souza");
    assert!(decided(&t, "beneficiary"));
}
