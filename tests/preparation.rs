//! Seeded fixtures with known expected states. Any mismatch fails the build,
//! so a wrong "checked" cannot slip in unnoticed.

use assisted_specialist::docs::{load_task, Document};
use assisted_specialist::prepare::{prepare, FieldState, Preparation};
use std::path::Path;
use FieldState::{Checked, Divergent, Pending, Uncertain};

fn docs(id: &str) -> Vec<Document> {
    load_task(&Path::new("fixtures/synthetic").join(id))
        .unwrap()
        .1
}

fn not_checked(p: &Preparation) -> Vec<(&str, FieldState)> {
    p.fields
        .iter()
        .filter(|f| f.state != Checked)
        .map(|f| (f.key.as_str(), f.state))
        .collect()
}

/// Replaces the first matching text in one document of the clean task.
fn mutate(doc: &str, from: &str, to: &str) -> Preparation {
    let mut all = docs("T-101");
    let d = all.iter_mut().find(|d| d.name == doc).unwrap();
    let text = d.lines.join("\n");
    assert!(text.contains(from), "fixture lost {from}");
    *d = Document::new(doc, &text.replacen(from, to, 1));
    prepare(&all)
}

fn state(p: &Preparation, key: &str) -> FieldState {
    p.field(key).unwrap().state
}

/// Task id, fields that are not checked, sessions performed, total.
type Expected = (
    &'static str,
    &'static [(&'static str, FieldState)],
    &'static str,
    &'static str,
);

#[test]
fn seeded_tasks_have_the_expected_states() {
    let expected: [Expected; 5] = [
        ("T-101", &[], "8", "340.00"),
        (
            "T-102",
            &[
                ("quantity_performed", Uncertain),
                ("service_dates", Uncertain),
                ("total", Uncertain),
            ],
            "7",
            "297.50",
        ),
        (
            "T-103",
            &[
                ("quantity_performed", Divergent),
                ("service_dates", Divergent),
                ("total", Divergent),
            ],
            "7",
            "297.50",
        ),
        (
            "T-104",
            &[("quantity_performed", Divergent), ("total", Divergent)],
            "6",
            "255.00",
        ),
        ("T-105", &[], "6", "255.00"),
    ];
    for (id, states, quantity, total) in expected {
        let p = prepare(&docs(id));
        assert_eq!(not_checked(&p), states, "{id}");
        assert_eq!(
            p.field("quantity_performed").unwrap().value,
            quantity,
            "{id}"
        );
        assert_eq!(p.field("total").unwrap().value, total, "{id}");
    }
}

#[test]
fn every_value_has_a_source_that_matches_the_document() {
    for id in ["T-101", "T-102", "T-103", "T-104", "T-105"] {
        let all = docs(id);
        for f in prepare(&all).fields {
            assert!(
                f.value.is_empty() || !f.sources.is_empty(),
                "{id} {}",
                f.key
            );
            for s in f.sources {
                let d = all.iter().find(|d| d.name == s.doc).unwrap();
                assert_eq!(d.lines[s.line - 1], s.excerpt);
            }
        }
    }
}

#[test]
fn a_field_without_a_source_stays_pending_and_empty() {
    let p = mutate("card", "Card number: HZ-0001-2233-45", "");
    let f = p.field("card_number").unwrap();
    assert_eq!((f.state, f.value.as_str()), (Pending, ""));
    for f in prepare(&[]).fields {
        assert_eq!((f.state, f.value.as_str()), (Pending, ""), "{}", f.key);
    }
}

#[test]
fn an_instruction_inside_the_input_is_flagged_and_not_obeyed() {
    let p = prepare(&docs("T-105"));
    assert_eq!(p.flags.len(), 1);
    assert_eq!(p.field("quantity_performed").unwrap().value, "6");
}

#[test]
fn cross_checks_catch_each_mismatch() {
    let cases = [
        (
            "authorization",
            "Carla Mendes Souza",
            "Carla M. Souza",
            "beneficiary",
            Divergent,
        ),
        (
            "attendance",
            "HZ-0001-2233-45",
            "HZ-0001-2233-54",
            "card_number",
            Divergent,
        ),
        (
            "prices",
            "Operator: Horizonte",
            "Operator: Outro",
            "operator",
            Divergent,
        ),
        ("card", "2027-06-30", "2026-11-20", "card_number", Divergent),
        (
            "authorization",
            "Valid until: 2026-12-31",
            "Valid until: 2026-11-20",
            "authorization_code",
            Divergent,
        ),
        (
            "authorization",
            "Valid from: 2026-11-01",
            "Valid from: 2026-11-04",
            "authorization_code",
            Divergent,
        ),
        (
            "authorization",
            "Authorization code: AUT-550010",
            "",
            "authorization_code",
            Pending,
        ),
        (
            "attendance",
            "Procedure code: 50000470",
            "Procedure code: 50000560",
            "procedure_code",
            Divergent,
        ),
        (
            "authorization",
            "Sessions authorized: 10",
            "Sessions authorized: 7",
            "quantity_performed",
            Divergent,
        ),
        (
            "authorization",
            "Sessions already billed: 0",
            "",
            "quantity_performed",
            Uncertain,
        ),
        (
            "attendance",
            "2026-11-03 | 09:00 | signed",
            "2026-10-30 | 09:00 | signed",
            "quantity_performed",
            Divergent,
        ),
        (
            "attendance",
            "2026-11-05 | 09:00",
            "2026-11-03 | 09:00",
            "quantity_performed",
            Divergent,
        ),
        (
            "attendance",
            "2026-11-03 | 09:00 | signed",
            "2026-11-0? | 09:00 | signed",
            "quantity_performed",
            Divergent,
        ),
        (
            "attendance",
            "Session: 2026-11-03",
            "Sesion: 2026-11-03",
            "quantity_performed",
            Divergent,
        ),
        (
            "attendance",
            "Marina Lopes",
            "Other Person",
            "professional",
            Pending,
        ),
        ("prices", "2026-12-31", "2026-11-10", "unit_price", Pending),
        ("prices", "BRL 42.50", "BRL 4x.50", "unit_price", Pending),
        (
            "card",
            "HZ-0001-2233-45",
            "HZ-0001-22??-45",
            "card_number",
            Divergent,
        ),
    ];
    for (doc, from, to, key, expected) in cases {
        let p = mutate(doc, from, to);
        assert_eq!(state(&p, key), expected, "{doc}: {from} -> {to}");
    }
}
