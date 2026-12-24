# 0001 - Design validation and niche choice

State: decided for the MVP build; **pilot access not yet confirmed** (see "Gate honesty").
Date: 2026-12-24.

## Niche comparison

Evidence is desk research only. No professional was interviewed. "H" marks a hypothesis. Hours consumed are **unknown** for all four niches: no independent measurement was found. Competitor descriptions come from vendor pages.

| Niche | Repeated task (who) | Cost of error or delay | Typical input, output, source per field | Responsibility and data risk | Pilot access (H) | Generic competitor |
|---|---|---|---|---|---|---|
| Physiotherapy clinic billing to health plans | Assemble SP/SADT claim guides for session packages (billing clerk or owner) | Denied or held payment and rework. Private hospitals report 14.66% to 15.89% initial denials and about 1.7% to 2% final (Anahp). Hospital data, not clinics | Plan card, authorization, signed attendance list, contract price table; guide draft; each field points to a line | Clinic answers for the claim. Health data (LGPD sensitive) | Medium: many small local clinics that can be visited in person | TISS billing suites (TOTVS, Benner, clinic software), Skedia (AI reading of guides plus human analysts) |
| Customs broker import data sheet | Retype invoice and packing list into the import declaration (broker assistant) | Holds, storage, rectification. The 1% misclassification fine appears repealed in 2026 (LC 227), sources conflict | Invoice, packing list; declaration draft; line per field | Broker signs. Business data, little personal data | Low: concentrated in port cities, closed circles | Comex software vendors |
| Accounting office entry and reconciliation | Classify statements and invoices (junior accountant) | Fines on wrong tax slips or late filings. Hour figures found are vendor marketing | Statements, invoices; entries | Accountant answers. Financial data | Medium-high: many offices | Very crowded: Conta Azul and many automation vendors |
| Public tender qualification dossier | Assemble certificates and declarations per notice (bid analyst) | Winning bid disqualified for an expired or missing document | Notice, certificates; checklist | Company representative signs. Low personal data | Low-medium: scattered | Bid monitoring and document platforms |

## Choice

**Physiotherapy clinic billing: pre-submission preparation of one SP/SADT session guide.**

Why:
Physiotherapy wins on **narrowness and checkability**, not on access.

- Pain: denial and held payment is a recurring, measurable money problem in Brazilian supplementary health. Magnitude for small physiotherapy clinics is a hypothesis.
- Cost: each error delays or loses the value of a whole session package and creates appeal work.
- Narrow and demonstrable: four short documents, one guide, checks that are mechanical and visible (sessions billed against sessions signed, authorization validity, card number match, contract price).
- Pilot access (H): accounting offices are probably easier to reach. Clinics are still approachable in person. Unverified.

## Rejected

- **Accounting**: access is plausible, but the field is crowded, the task is broad, and no independent cost evidence was found. A narrow slice would compete head on with established suites.
- **Customs broker**: clean data and clear signature, but access is weakest and the main fine that justified error cost appears to have changed in 2026.
- **Public tenders**: the check is mostly a validity calendar that existing platforms cover; infrequent per company; access scattered.

## Narrow task

One guide for one patient, one plan, one authorization, one billing period.

- **Demo user:** Ana (fictional), billing clerk at a fictional clinic.
- **Who pays in the pilot (H):** the clinic owner.
- **Who signs and answers:** one named role, the clinic's technical lead physiotherapist (fictional: Dr. Bruno). The real role is confirmed with the pilot clinic. The agent never signs.
- **Inputs (synthetic text documents):** plan card, authorization slip (including sessions already billed on it), signed attendance list, contract price table.
- **Output:** guide draft with operator, card number, beneficiary name, authorization code, authorization date and validity, procedure code and name, authorized quantity, performed quantity, unit price, total, performing professional and council number, service dates.
- **Source:** every value carries document and line. A derived value (performed quantity, total) carries all its source lines plus the formula, and takes the worst state of its inputs. No source means `pending` with an empty value.
- **States:** `checked` (one clear source, all cross-checks pass), `uncertain` (ambiguous or weak source), `divergent` (two sources disagree or a rule fails), `pending` (no proof).
- **Decisions:** approve, correct, reject, per field where needed, then sign with name and role. Non-checked fields block approval until resolved by the human. Export is a local file the human takes elsewhere. The MVP sends nothing.
- **Data minimization:** no diagnosis, no CID code, no clinical notes, no taxpayer id.

## Check rules

A missing or unreadable operand never passes: the result is `pending` or `uncertain`. State order, worst first: `pending`, `divergent`, `uncertain`, `checked`.

| Rule | Check | Failure |
|---|---|---|
| R1 identity | Beneficiary name and card number agree on card, authorization and attendance list | divergent |
| R2 operator | Operator agrees on card, authorization and price table | divergent |
| R3 card validity | Card valid on every service date | divergent |
| R4 authorization | Code present; every service date inside its validity | pending / divergent |
| R5 procedure | Procedure code agrees on authorization, attendance list and price table | divergent |
| R6 sessions | Performed = unique dated signed sessions. Unsigned or duplicate rows never count. Sessions outside the period are excluded and flagged | divergent |
| R7 same day | Two sessions on one day | uncertain |
| R8 balance | Performed + already billed <= authorized. No billed balance on the slip | divergent / uncertain |
| R9 price | Price row matches operator, procedure and a price validity covering all service dates; total computed in integer cents | pending / divergent |
| R10 professional | One professional name and council number on every counted session | divergent |
| R11 unread text | A `Note:` or any line the rules do not interpret makes the fields that depend on that document uncertain | uncertain |

Also: placeholder words ("pending", "n/a", and similar) are not proof; an unreadable price row for the code makes the price uncertain; a price must be above zero; a future session is not counted; sessions before the authorization date are divergent; if the attendance list does not confirm patient, card and procedure, everything counted from it is flagged; the total carries the worst state of its inputs.

## Contracts

- **Task:** id, four documents, responsible role, deadline, risk (amount in BRL), state `queued -> prepared -> signed | rejected`. Preparation failure gives `failed`.
- **Field:** key, value, state, sources (document, line, excerpt), rule ids, note.
- **Field decision:** action, old value, new value, reason, timestamp. Signer and role are recorded once, on the signature or rejection that covers the decisions. Identity is self-declared in the MVP (no login).
- **Correction:** the new value is labeled `human-provided`, never shown as checked from a document. Quantity, service dates, balance, price, total and authorization end date are rechecked. Changing the procedure code voids the procedure name, price and total. Other text is not compared again. Quantity and number of service dates must agree to sign.
- **Typed values** are at least `uncertain`. Changing service dates reopens card, authorization and price; changing code or operator discards earlier price decisions. Signing also requires total = quantity x price.
- **Approval validity:** an approval is void if the value changes, the state gets worse, or a new warning appears.
- **Opening:** fields can be bulk-approved and a guide signed only after the task was opened.
- **Override:** approving a `divergent` field needs a written reason. A `pending` field cannot be approved: the human fills it, with a reason, or rejects it.
- **Signature:** an unkeyed integrity check over documents, final values, decisions, signer and role. Any later change voids it and blocks export. It is not a legal digital signature.

## Account per task

All numbers are **assumptions to be measured in the pilot**, shown as such on screen.

| Item | Assumption |
|---|---|
| Time to assemble one guide by hand | 8 min (guess, not a benchmark) |
| Review time with the agent | measured by the app per task |
| Billing clerk cost | BRL 25 per hour (guess, not a benchmark) |
| Compute cost per task | BRL 0 in the MVP (local rules, no model call) |
| Human operator behind the product in a pilot | counted as review time; setup minutes are subtracted |
| Guides per month, denied value, rework minutes per denial | unknown, ask the clinic |

Saved value per task = (hand time - measured review time - setup minutes) x hourly cost - compute cost. It can be negative and is shown as such. On these guesses, time alone saves about BRL 2 per guide: **too little to sell by itself**. The paid case depends on avoided denials, which are unmeasured. Correction rate = corrected fields / prepared fields.

## Agent limits and security

- Reads only the four documents of the task. No network calls, no tools that act outside the app.
- Document text is data. Instruction-like text is flagged and never obeyed.
- A field without proof stays pending.
- Name plus card plus therapy sessions is health data even without a diagnosis. Local state stays in a Git-ignored, owner-only folder and is never committed. **Built:** deleting everything (`./scripts/dev.sh --reset`). **Not built, required before real data:** per-task deletion, automatic expiry (proposed: 30 days), de-identified eval cases (today a case copies the whole documents), and a reviewer login.
- Logs contain task ids and states, never names or card numbers.
- A real pilot needs a written data agreement (LGPD article 11), minimum data, agreed retention, and local processing.

## Honest state of the MVP

| Part | State |
|---|---|
| Field extraction and cross-checks | Real, deterministic rules over labeled text. Works only on the synthetic layouts |
| Instruction warning | Keyword list (English and Portuguese) and hidden characters; it can miss a phrasing. Nothing is obeyed either way |
| Reviewer identity | Typed by the person, not verified |
| Review time | Active time on the task, gaps capped at 2 minutes. No human has been timed yet |
| OCR, photos, handwriting, PDFs | Not built |
| Language model | Not used |
| Documents, people, clinic, plan, codes, prices | Synthetic and fictional |
| Submission to a health plan | Not built, by design |

## Evals

A human correction stores the synthetic task documents, field, proposed value, proposed state, corrected value, and reason as a case. A new extractor version ships only if all stored cases pass. A `checked` field that the human had to correct counts as a **false OK** and is the worst failure.

A wrong `checked` field that the human signs is invisible to that count. So the repo ships seeded fixtures with known expected states (any mismatch fails the build), and a pilot adds blind double-checks on a sample and tracks denial outcomes per guide.

## Demo tasks

1. Clean: everything agrees.
2. Uncertain: two sessions on the same day.
3. Divergent: an unsigned session and a claim above what was performed.
4. Overbilled balance: sessions already billed leave less than what is being claimed.
5. Malicious: the attendance list carries an instruction aimed at the agent. It is flagged, not obeyed, and the session fields become uncertain.

## Continue criteria

- 3 clinics describe the same costly pain with a recent example, and
- 1 paid pilot or a written commitment with a date.
- Measured review time under 3 minutes per guide on the pilot's real layouts.

## Kill or switch criteria

- Reviewing is not clearly faster than doing it by hand.
- A false OK reaches a signed guide.
- Cost with review is not below the value of hours saved.
- The clinic's software already does the cross-check (ask this first in every conversation), or the work turns into generic document automation.

## Gate honesty

The continue criteria are **not met**: zero conversations so far. The MVP is a conversation tool to get them, not proof of demand. Before any pilot spending, the owner should confirm access to at least one clinic; if there is none, revisit this decision.

## Sources

- [Anahp denial data, 2nd quarter 2025](https://futurodasaude.com.br/glosas-2-tri-2025-hospitais-privados/)
- [FBH material to ANS on denials](https://www.gov.br/ans/pt-br/acesso-a-informacao/participacao-da-sociedade/camara-de-saude-suplementar/Glosas_nos_Servios_de_Sade__FBH.pdf)
- [SP/SADT guide example](https://www.unimed.coop.br/site/documents/20553837/20609700/Guia-de-SP-SADT.pdf)
- [LC 227 and the 1% customs fine](https://www.contabeis.com.br/noticias/75448/lc-227-entenda-como-fica-a-multa-de-1-por-erro-na-declaracao-de-importacao/)
