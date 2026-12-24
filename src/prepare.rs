//! Deterministic preparation of one SP/SADT session guide.
//! Rules R1-R10 are defined in docs/decisoes/0001-validacao-desenho.md.
//! A missing or unreadable operand never passes.

use crate::docs::{documents_hash, instruction_like, Document, Source};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};

/// Ordered from best to worst, so `max` picks the worst state.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum FieldState {
    Checked,
    Uncertain,
    Divergent,
    Pending,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Field {
    pub key: String,
    pub label: String,
    /// Empty when there is no proof.
    pub value: String,
    pub state: FieldState,
    pub sources: Vec<Source>,
    pub rules: Vec<String>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preparation {
    pub fields: Vec<Field>,
    /// Instruction-like lines found in the input. Shown, never obeyed.
    pub flags: Vec<Source>,
    pub docs_hash: String,
    /// Sessions already billed on the authorization, when the slip says so.
    pub billed: Option<u32>,
}

impl Preparation {
    pub fn field(&self, key: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.key == key)
    }
}

impl Field {
    fn new(key: &str, label: &str) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            value: String::new(),
            state: FieldState::Checked,
            sources: Vec::new(),
            rules: Vec::new(),
            notes: Vec::new(),
        }
    }

    pub(crate) fn flag(&mut self, rule: &str, state: FieldState, note: impl Into<String>) {
        self.state = self.state.max(state);
        if !self.rules.iter().any(|r| r == rule) {
            self.rules.push(rule.into());
        }
        self.notes.push(note.into());
    }

    fn cite(&mut self, source: Source) {
        if !self.sources.contains(&source) {
            self.sources.push(source);
        }
    }

    fn finish(mut self) -> Self {
        if self.value.is_empty() {
            self.state = FieldState::Pending;
        }
        self
    }
}

enum Read {
    Missing,
    Conflict(Vec<Source>),
    One(String, Source),
}

/// Words people type where a value is still missing. Never proof.
pub fn is_placeholder(value: &str) -> bool {
    const WORDS: [&str; 19] = [
        "pending",
        "pendente",
        "n/a",
        "na",
        "none",
        "null",
        "tbd",
        "unknown",
        "-",
        "--",
        "x",
        "xxx",
        "a confirmar",
        "not informed",
        "nao informado",
        "não informado",
        "illegible",
        "ilegivel",
        "ilegível",
    ];
    WORDS.contains(&value.trim().to_lowercase().as_str())
}

fn valid_time(s: &str) -> bool {
    s.split_once(':').is_some_and(|(h, m)| {
        h.len() == 2
            && m.len() == 2
            && h.parse::<u8>().is_ok_and(|h| h < 24)
            && m.parse::<u8>().is_ok_and(|m| m < 60)
    })
}

/// Today in UTC as YYYY-MM-DD: a session after it cannot have happened.
pub fn date_of(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64 + 719_468;
    let era = days / 146_097;
    let doe = days - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn read(docs: &[Document], doc: &str, key: &str) -> Read {
    let mut all = docs
        .iter()
        .filter(|d| d.name == doc)
        .flat_map(|d| d.values(key))
        .filter(|(v, _)| !v.is_empty())
        .collect::<Vec<_>>();
    match all.len() {
        0 => Read::Missing,
        _ if all.iter().all(|(v, _)| is_placeholder(v)) => Read::Missing,
        _ if all.iter().any(|(v, _)| *v != all[0].0) => {
            Read::Conflict(all.into_iter().map(|(_, s)| s).collect())
        }
        _ => {
            let (v, s) = all.swap_remove(0);
            Read::One(v, s)
        }
    }
}

/// A field copied from one document and compared with others.
fn copied(
    docs: &[Document],
    key: &str,
    label: &str,
    primary: (&str, &str),
    others: &[&str],
    rule: &str,
) -> Field {
    let mut f = Field::new(key, label);
    match read(docs, primary.0, primary.1) {
        Read::Missing => f.flag(
            rule,
            FieldState::Pending,
            format!("No \"{}\" line in {}.", primary.1, primary.0),
        ),
        Read::Conflict(sources) => {
            sources.into_iter().for_each(|s| f.cite(s));
            f.flag(
                rule,
                FieldState::Pending,
                format!("{} gives two different values.", primary.0),
            );
        }
        Read::One(value, source) => {
            let needs_digit = ["card_number", "authorization_code", "procedure_code"];
            if needs_digit.contains(&key) && !value.chars().any(|c| c.is_ascii_digit()) {
                f.flag(
                    rule,
                    FieldState::Uncertain,
                    "This does not look like a code.",
                );
            }
            if value.contains('?') {
                f.flag(
                    rule,
                    FieldState::Uncertain,
                    "Part of the value is unreadable.",
                );
            }
            f.value = value;
            f.cite(source);
        }
    }
    for other in others {
        match read(docs, other, primary.1) {
            Read::Missing => f.flag(
                rule,
                FieldState::Uncertain,
                format!("Not confirmed: {other} has no \"{}\".", primary.1),
            ),
            Read::Conflict(sources) => {
                sources.into_iter().for_each(|s| f.cite(s));
                f.flag(
                    rule,
                    FieldState::Divergent,
                    format!("{other} contradicts itself."),
                );
            }
            Read::One(value, source) => {
                if !f.value.is_empty() && value != f.value {
                    f.flag(
                        rule,
                        FieldState::Divergent,
                        format!("{other} says \"{value}\"."),
                    );
                }
                f.cite(source);
            }
        }
    }
    f
}

pub fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| {
        s.get(r)
            .filter(|p| p.bytes().all(|c| c.is_ascii_digit()))
            .and_then(|p| p.parse::<u32>().ok())
    };
    let (Some(y), Some(m), Some(d)) = (num(0..4), num(5..7), num(8..10)) else {
        return false;
    };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let last = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=last).contains(&d)
}

/// "42.50" or "BRL 42.50" to integer cents.
pub fn parse_cents(s: &str) -> Option<i64> {
    let s = s.trim().strip_prefix("BRL ").unwrap_or(s.trim());
    let (whole, frac) = s.split_once('.')?;
    let digits = |p: &str| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit());
    if !digits(whole) || whole.len() > 7 || frac.len() != 2 || !digits(frac) {
        return None;
    }
    Some(whole.parse::<i64>().ok()? * 100 + frac.parse::<i64>().ok()?)
}

pub fn money(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

fn range(value: &str) -> Option<(&str, &str)> {
    let (a, b) = value.split_once(" to ")?;
    (valid_date(a) && valid_date(b) && a <= b).then_some((a, b))
}

struct Session {
    date: String,
    time: String,
    professional: String,
    council: String,
    source: Source,
}

struct Sessions {
    counted: Vec<Session>,
    /// (rule, state, note, source) that apply to the count and to the dates.
    issues: Vec<(&'static str, FieldState, String, Option<Source>)>,
}

fn sessions(docs: &[Document]) -> Sessions {
    const KNOWN: [&str; 8] = [
        "Clinic",
        "Beneficiary",
        "Card number",
        "Procedure code",
        "Billing period",
        "Session",
        "Front desk total",
        "Note",
    ];
    let today = date_of(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    );
    use FieldState::{Divergent, Uncertain};
    let mut out = Sessions {
        counted: Vec::new(),
        issues: Vec::new(),
    };
    let Some(doc) = docs.iter().find(|d| d.name == "attendance") else {
        return out;
    };
    let period = match read(docs, "attendance", "Billing period") {
        Read::One(v, _) => range(&v).map(|(a, b)| (a.to_string(), b.to_string())),
        _ => None,
    };
    if period.is_none() {
        out.issues.push((
            "R6",
            Uncertain,
            "No readable billing period: dates were not filtered.".into(),
            None,
        ));
    }
    for (i, line) in doc.lines.iter().enumerate() {
        if i == 0 && line.trim() == "ATTENDANCE LIST - synthetic document" {
            continue;
        }
        let key = line.split_once(':').map(|(k, _)| k.trim());
        if line.trim().is_empty() || key.is_some_and(|k| KNOWN.contains(&k) && k != "Session") {
            continue;
        }
        let source = doc.source(i);
        let row = i + 1;
        let parts: Vec<&str> = match line.split_once(':') {
            Some((_, v)) if key == Some("Session") => v.split('|').map(str::trim).collect(),
            _ => Vec::new(),
        };
        let &[date, time, signature, professional, council] = parts.as_slice() else {
            out.issues.push((
                "R6",
                Uncertain,
                format!("Line {row} could not be read and was not counted."),
                Some(source),
            ));
            continue;
        };
        let readable = valid_date(date)
            && valid_time(time)
            && [professional, council]
                .iter()
                .all(|p| !p.is_empty() && !p.contains('?') && !is_placeholder(p))
            && council.chars().any(|c| c.is_ascii_digit());
        let reason = if !readable {
            Some((Uncertain, "is unreadable"))
        } else if date > today.as_str() {
            Some((Divergent, "is in the future"))
        } else if signature != "signed" {
            Some((Divergent, "is not signed"))
        } else if period
            .as_ref()
            .is_some_and(|(a, b)| date < a.as_str() || date > b.as_str())
        {
            Some((Divergent, "is outside the billing period"))
        } else if out.counted.iter().any(|s| s.date == date && s.time == time) {
            Some((Divergent, "is a duplicate"))
        } else {
            None
        };
        if let Some((state, why)) = reason {
            out.issues.push((
                "R6",
                state,
                format!("Line {row} {why} and was not counted."),
                Some(source),
            ));
            continue;
        }
        if out.counted.iter().any(|s| s.date == date) {
            out.issues.push((
                "R7",
                Uncertain,
                format!("Two sessions on {date}: confirm the plan allows it."),
                Some(source.clone()),
            ));
        }
        out.counted.push(Session {
            date: date.into(),
            time: time.into(),
            professional: professional.into(),
            council: council.into(),
            source,
        });
    }
    out
}

struct PriceRow {
    name: String,
    cents: i64,
    from: String,
    to: String,
    source: Source,
}

/// Readable rows for the code, and rows that mention it but cannot be read.
fn price_rows(docs: &[Document], code: &str) -> (Vec<PriceRow>, Vec<Source>) {
    let mut rows = Vec::new();
    let mut unreadable = Vec::new();
    for (v, source) in docs
        .iter()
        .filter(|d| d.name == "prices")
        .flat_map(|d| d.values("Price"))
    {
        let parts: Vec<&str> = v.split('|').map(str::trim).collect();
        let parsed = match parts.as_slice() {
            &[row_code, name, price, validity] => range(validity)
                .zip(parse_cents(price).filter(|c| *c > 0))
                .map(|((from, to), cents)| (row_code, name, cents, from, to)),
            _ => None,
        };
        match parsed {
            Some((row_code, name, cents, from, to)) if row_code == code => rows.push(PriceRow {
                name: name.into(),
                cents,
                from: from.into(),
                to: to.into(),
                source,
            }),
            Some((row_code, ..)) if row_code.bytes().all(|c| c.is_ascii_digit()) => {}
            _ => unreadable.push(source),
        }
    }
    (rows, unreadable)
}

/// R3, R4: every counted date must fall inside the limits.
fn check_dates(
    f: &mut Field,
    rule: &str,
    docs: &[Document],
    doc: &str,
    from_key: Option<&str>,
    until_key: &str,
    dates: &[String],
) {
    if dates.is_empty() {
        f.flag(
            rule,
            FieldState::Uncertain,
            "No service date to check validity against.",
        );
    }
    for (key, is_start) in from_key
        .map(|k| (k, true))
        .into_iter()
        .chain([(until_key, false)])
    {
        match read(docs, doc, key) {
            Read::One(limit, source) if valid_date(&limit) => {
                f.cite(source);
                let outside = dates
                    .iter()
                    .any(|d| if is_start { *d < limit } else { *d > limit });
                if outside {
                    f.flag(
                        rule,
                        FieldState::Divergent,
                        format!("A session falls outside \"{key}: {limit}\"."),
                    );
                }
            }
            _ => f.flag(
                rule,
                FieldState::Uncertain,
                format!("No readable \"{key}\" in {doc}."),
            ),
        }
    }
}

fn number(f: &mut Field, rule: &str) -> Option<u32> {
    let n = f.value.parse::<u32>().ok().filter(|n| *n <= 999);
    if n.is_none() && !f.value.is_empty() {
        f.flag(
            rule,
            FieldState::Pending,
            format!("\"{}\" is not a readable number.", f.value),
        );
        f.value.clear();
    }
    n
}

fn require_date(f: &mut Field, rule: &str) {
    if !f.value.is_empty() && !valid_date(&f.value) {
        f.flag(
            rule,
            FieldState::Pending,
            format!("\"{}\" is not a readable date.", f.value),
        );
        f.value.clear();
    }
}

const FROM_ATTENDANCE: [&str; 4] = [
    "quantity_performed",
    "service_dates",
    "professional",
    "council_number",
];

fn flag_all(fields: &mut [Field], keys: &[&str], rule: &str, state: FieldState, note: &str) {
    for f in fields.iter_mut().filter(|f| keys.contains(&f.key.as_str())) {
        f.flag(rule, state, note);
    }
}

/// The sessions only count if the list is for this patient and procedure.
fn attendance_identity(docs: &[Document], fields: &mut [Field]) {
    for (key, other) in [
        ("Beneficiary", "card"),
        ("Card number", "card"),
        ("Procedure code", "authorization"),
    ] {
        let state = match (read(docs, "attendance", key), read(docs, other, key)) {
            (Read::One(a, _), Read::One(b, _)) if a == b => continue,
            (Read::One(..), Read::One(..)) => FieldState::Divergent,
            _ => FieldState::Uncertain,
        };
        let note = format!("The attendance list does not confirm \"{key}\".");
        flag_all(fields, &FROM_ATTENDANCE, "R1", state, &note);
    }
}

/// A line the rules do not understand may change the claim, so a person reads it.
fn unread_lines(docs: &[Document], fields: &mut [Field]) {
    const TITLES: [(&str, &str); 4] = [
        ("card", "HEALTH PLAN CARD - synthetic document"),
        ("authorization", "AUTHORIZATION SLIP - synthetic document"),
        ("attendance", "ATTENDANCE LIST - synthetic document"),
        ("prices", "CONTRACT PRICE TABLE - synthetic document"),
    ];
    const CLINIC_LINE: &str = "Clinic: Clinica Passo Firme (fictional)";
    let known: [(&str, &[&str], &[&str]); 4] = [
        (
            "card",
            &["Operator", "Beneficiary", "Card number", "Valid until"],
            &["card_number", "beneficiary"],
        ),
        (
            "authorization",
            &[
                "Operator",
                "Beneficiary",
                "Card number",
                "Authorization code",
                "Authorized on",
                "Valid from",
                "Valid until",
                "Procedure code",
                "Procedure name",
                "Sessions authorized",
                "Sessions already billed",
            ],
            &[
                "authorization_code",
                "quantity_authorized",
                "quantity_performed",
            ],
        ),
        (
            "attendance",
            &[
                "Beneficiary",
                "Card number",
                "Procedure code",
                "Billing period",
                "Session",
                "Front desk total",
            ],
            &["quantity_performed", "service_dates"],
        ),
        ("prices", &["Operator", "Price"], &["unit_price"]),
    ];
    for (name, keys, affected) in known {
        let Some(doc) = docs.iter().find(|d| d.name == name) else {
            continue;
        };
        for (i, line) in doc.lines.iter().enumerate() {
            let key = line.split_once(':').map(|(k, _)| k.trim());
            let header = i == 0 && TITLES.contains(&(name, line.trim()));
            let clinic = name == "attendance" && line.trim() == CLINIC_LINE;
            if header || clinic || line.trim().is_empty() || key.is_some_and(|k| keys.contains(&k))
            {
                continue;
            }
            let note = format!(
                "Line {} of the {name} document was not interpreted. Read it.",
                i + 1
            );
            for f in fields
                .iter_mut()
                .filter(|f| affected.contains(&f.key.as_str()))
            {
                f.flag("R11", FieldState::Uncertain, note.clone());
                f.cite(doc.source(i));
            }
        }
    }
}

pub fn prepare(docs: &[Document]) -> Preparation {
    use FieldState::{Divergent, Pending, Uncertain};
    let found = sessions(docs);
    let dates: Vec<String> = found.counted.iter().map(|s| s.date.clone()).collect();

    let operator = copied(
        docs,
        "operator",
        "Health plan operator",
        ("card", "Operator"),
        &["authorization", "prices"],
        "R2",
    );
    let mut card_number = copied(
        docs,
        "card_number",
        "Card number",
        ("card", "Card number"),
        &["authorization", "attendance"],
        "R1",
    );
    check_dates(
        &mut card_number,
        "R3",
        docs,
        "card",
        None,
        "Valid until",
        &dates,
    );
    let beneficiary = copied(
        docs,
        "beneficiary",
        "Beneficiary",
        ("card", "Beneficiary"),
        &["authorization", "attendance"],
        "R1",
    );
    let auth =
        |key, label, name, rule| copied(docs, key, label, ("authorization", name), &[], rule);
    let mut code = auth(
        "authorization_code",
        "Authorization code",
        "Authorization code",
        "R4",
    );
    check_dates(
        &mut code,
        "R4",
        docs,
        "authorization",
        Some("Valid from"),
        "Valid until",
        &dates,
    );
    let mut authorized_on = auth("authorization_date", "Authorized on", "Authorized on", "R4");
    require_date(&mut authorized_on, "R4");
    if dates.iter().any(|d| *d < authorized_on.value) {
        authorized_on.flag(
            "R4",
            Divergent,
            "A session happened before the authorization.",
        );
    }
    let mut valid_until = auth(
        "authorization_valid_until",
        "Authorization valid until",
        "Valid until",
        "R4",
    );
    require_date(&mut valid_until, "R4");
    check_dates(
        &mut valid_until,
        "R4",
        docs,
        "authorization",
        Some("Valid from"),
        "Valid until",
        &dates,
    );

    let mut procedure = copied(
        docs,
        "procedure_code",
        "Procedure code",
        ("authorization", "Procedure code"),
        &["attendance"],
        "R5",
    );
    let (rows, unreadable_prices) = price_rows(docs, &procedure.value);
    let mut procedure_name = auth("procedure_name", "Procedure", "Procedure name", "R5");
    if rows.is_empty() {
        procedure.flag(
            "R5",
            Divergent,
            "The code is not in the contract price table.",
        );
        procedure_name.flag("R5", Uncertain, "Not confirmed by the price table.");
    }
    for row in &rows {
        procedure.cite(row.source.clone());
        procedure_name.cite(row.source.clone());
        if row.name != procedure_name.value {
            procedure_name.flag(
                "R5",
                Divergent,
                format!("Price table says \"{}\".", row.name),
            );
        }
    }

    let mut authorized = auth(
        "quantity_authorized",
        "Sessions authorized",
        "Sessions authorized",
        "R8",
    );
    let authorized_n = number(&mut authorized, "R8");

    let mut performed = Field::new("quantity_performed", "Sessions performed");
    let mut service_dates = Field::new("service_dates", "Service dates");
    for s in &found.counted {
        performed.cite(s.source.clone());
        service_dates.cite(s.source.clone());
    }
    for (rule, state, note, source) in &found.issues {
        for f in [&mut performed, &mut service_dates] {
            f.flag(rule, *state, note.clone());
            if let Some(s) = source {
                f.cite(s.clone());
            }
        }
    }
    let count = found.counted.len() as u32;
    if count > 0 {
        performed.value = count.to_string();
        performed.notes.push(format!(
            "Counted {count} signed, unique sessions inside the period."
        ));
        service_dates.value = dates.join(", ");
    } else {
        performed.flag("R6", Pending, "No session could be counted.");
    }
    match read(docs, "attendance", "Front desk total") {
        Read::One(total, source) => {
            performed.cite(source);
            if total.parse::<u32>() != Ok(count) {
                performed.flag(
                    "R6",
                    Divergent,
                    format!("Front desk total says {total}; {count} can be proven."),
                );
            }
        }
        _ => performed.flag("R6", Uncertain, "No front desk total to compare with."),
    }
    let billed = match read(docs, "authorization", "Sessions already billed") {
        Read::One(v, source) => v.parse::<u32>().ok().map(|n| (n, source)),
        _ => None,
    };
    match (&billed, authorized_n) {
        (Some((b, source)), Some(a)) => {
            performed.cite(source.clone());
            if let Some(s) = authorized.sources.first() {
                performed.cite(s.clone());
            }
            if count.saturating_add(*b) > a {
                performed.flag(
                    "R8",
                    Divergent,
                    format!("{count} performed + {b} already billed exceeds {a} authorized."),
                );
            }
        }
        _ => performed.flag("R8", Uncertain, "Authorization balance cannot be verified."),
    }

    let covering: Vec<&PriceRow> = rows
        .iter()
        .filter(|r| !dates.is_empty() && dates.iter().all(|d| *d >= r.from && *d <= r.to))
        .collect();
    let mut unit_price = Field::new("unit_price", "Unit price (BRL)");
    let mut price_cents = None;
    // Another price for part of the period makes the choice ambiguous.
    let conflicting = covering.first().is_some_and(|first| {
        rows.iter()
            .any(|r| r.cents != first.cents && dates.iter().any(|d| *d >= r.from && *d <= r.to))
    });
    let covering = if conflicting {
        rows.iter().collect()
    } else {
        covering
    };
    match covering.as_slice() {
        [row] => {
            unit_price.value = money(row.cents);
            unit_price.cite(row.source.clone());
            price_cents = Some(row.cents);
            if operator.state == Divergent {
                unit_price.flag(
                    "R9",
                    Divergent,
                    "The price table may belong to another operator.",
                );
            } else if operator.state != FieldState::Checked {
                unit_price.flag("R9", Uncertain, "Price table operator is not confirmed.");
            }
        }
        [] => unit_price.flag(
            "R9",
            Pending,
            "No price covers this procedure on every service date.",
        ),
        many => {
            many.iter().for_each(|r| unit_price.cite(r.source.clone()));
            unit_price.flag("R9", Pending, "Several prices cover these dates.");
        }
    }

    if !unreadable_prices.is_empty() {
        unreadable_prices
            .into_iter()
            .for_each(|s| unit_price.cite(s));
        unit_price.flag(
            "R9",
            Uncertain,
            "A price row in the table could not be read.",
        );
    }
    if procedure.state != FieldState::Checked {
        unit_price.flag(
            "R9",
            procedure.state,
            "The procedure code is not confirmed.",
        );
    }

    let mut total = Field::new("total", "Total (BRL)");
    for s in performed.sources.iter().chain(&unit_price.sources) {
        total.cite(s.clone());
    }
    total.state = performed.state.max(unit_price.state);
    total.rules.push("R9".into());
    match price_cents {
        Some(p) if count > 0 => {
            total.value = money(p * i64::from(count));
            total.notes.push(format!("{count} x BRL {}", money(p)));
        }
        _ => total.flag(
            "R9",
            Pending,
            "Cannot be computed without quantity and price.",
        ),
    }

    let professional = |key, label, pick: fn(&Session) -> &String| {
        let mut f = Field::new(key, label);
        let distinct: BTreeSet<&String> = found.counted.iter().map(pick).collect();
        found.counted.iter().for_each(|s| f.cite(s.source.clone()));
        match distinct.len() {
            0 => f.flag("R10", Pending, "No counted session names a professional."),
            1 => f.value = pick(&found.counted[0]).clone(),
            _ => f.flag(
                "R10",
                Divergent,
                "More than one professional across sessions.",
            ),
        }
        f
    };
    let name = professional("professional", "Performing professional", |s| {
        &s.professional
    });
    let council = professional("council_number", "Council number", |s| &s.council);

    let mut fields = [
        operator,
        card_number,
        beneficiary,
        code,
        authorized_on,
        valid_until,
        procedure,
        procedure_name,
        authorized,
        performed,
        service_dates,
        unit_price,
        total,
        name,
        council,
    ]
    .into_iter()
    .map(Field::finish)
    .collect::<Vec<_>>();
    attendance_identity(docs, &mut fields);
    unread_lines(docs, &mut fields);
    let worst = |key: &str| fields.iter().find(|f| f.key == key).map(|f| f.state);
    let inputs = worst("quantity_performed").max(worst("unit_price"));
    if let (Some(state), Some(total)) = (inputs, fields.iter_mut().find(|f| f.key == "total")) {
        total.state = total.state.max(state);
    }

    Preparation {
        fields,
        flags: instruction_like(docs),
        docs_hash: documents_hash(docs),
        billed: billed.map(|(n, _)| n),
    }
}
