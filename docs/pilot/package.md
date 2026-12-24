# Pilot package

State: no clinic contacted yet. Nothing here is evidence of demand.

## Offer to test

For one physiotherapy clinic: we prepare SP/SADT session guides from their documents, their person reviews and signs, they submit as they do today. A person on our side may be doing part of the preparation behind the software, and the clinic is told so.

Price: not decided. Ask what one denied guide costs them before naming a number.

## Before any real data

All of these are open:

- [ ] Written data agreement under LGPD (article 11, health data): purpose, minimum fields, who accesses, retention, deletion.
- [ ] Per-task deletion and automatic expiry built.
- [ ] Eval cases de-identified (today they copy the whole documents).
- [ ] Reviewer login, so a signature is tied to a person.
- [ ] Input path for their real document layouts (photos, PDFs, their system export). The MVP reads only the synthetic text layout.
- [ ] Parser checked on their layouts with a blind double check.

## Conversations (no data needed)

Use [conversation-script.pt-BR.md](conversation-script.pt-BR.md). Target: 3 clinics.

First disqualifier to ask: does your current software already compare the guide with the signed list and the authorization balance?

## What to measure in the pilot

| Metric | How |
|---|---|
| Time by hand per guide | Stopwatch on 20 guides before the pilot |
| Review time per guide | App active time, checked with a stopwatch |
| Correction and rejection rate | App |
| False OK | Blind double check of a sample, plus denial outcomes per guide |
| Denied value and rework minutes | Clinic records, before and during |
| Cost per guide | Review time plus setup and operator minutes, plus compute |

## Continue

3 clinics describe the same costly pain with a recent example, 1 paid pilot or written commitment with a date, and measured review under 3 minutes per guide.

## Kill or switch

Review is not clearly faster than by hand; a false OK reaches a signed guide; cost is above the value saved; their software already does the check; or the work becomes generic document automation.
