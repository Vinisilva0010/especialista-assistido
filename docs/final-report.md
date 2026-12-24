# Final report - local MVP

## What was built

A local review desk for one task: a physiotherapy clinic's SP/SADT session guide, prepared from four synthetic documents. Each value shows its source line; unproven values stay blank or marked; a person approves, corrects or rejects and signs; the signed guide is a local file. Nothing is sent. Rust server, plain web page, one command: `./scripts/dev.sh`.

## Niche

Chosen from desk research only (see [decision 0001](decisoes/0001-validacao-desenho.md)). It won on a narrow, checkable task, **not** on proven access or demand. No clinic has been contacted.

## Evidence

| Claim | Proof |
|---|---|
| Format, lint, tests, release build, eval cases | `bash scripts/check.sh` |
| Flow in a real browser, desktop and mobile | `scripts/visual_gate.py` |
| One command | started from a clean clone |

Screenshots (local, Git-ignored), in `screenshots/`: `desktop-` and `mobile-` followed by `1-guide-open.png`, `2-first-screen.png`, `3-uncertain.png`, `4-hostile-input.png`, `5-approval-before-stamp.png`, `6-approval-signed.png`.

## Independent review

A security review and an adversarial review ran against the finished desk. They signed wrong guides, including overbilled ones, and showed wrong values as checked. Each reproduced path was fixed with a regression test. The adversarial reviewer checked twice more; the first recheck found a new critical bug introduced by a fix. The last three findings (R1-R3) were fixed with tests **but not independently rechecked**.

Treat "checked" as: passed these rules on this synthetic layout. Free text can still say something the rules do not catch, so this is not ready for real claims.

## Not done

- No human has been timed, so "faster than by hand" is unproven. The 8 minute baseline and BRL 25/h are guesses. On those guesses a guide saves at most about BRL 3, too little to sell on time alone.
- No OCR, photos or PDFs; no language model; no submission to a plan.
- No login, per-task deletion, expiry or de-identified evals. Required before real data.
- The demo is a written script ([demo-90s.md](demo-90s.md)), not a recording.
- Eval cases live in local state; a correction of a checked field makes `check.sh` fail until the rules handle it or the state is reset.

## Next step for the owner

Talk to one physiotherapy clinic with the [PT-BR script](pilot/conversation-script.pt-BR.md). Ask first whether their software already does these checks. If it does, or no clinic is reachable, revisit the niche.
