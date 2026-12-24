# Assisted Specialist

**A local review desk that prepares a physiotherapy clinic's session claim guide from four documents, shows the source line behind each value, and leaves the decision and the signature to a person.**

> A local MVP that runs on synthetic data. It has no users, no revenue and no validated demand, and it is not ready for real patient data.

## The interface

A task with two sessions on the same day: the software marks it uncertain and asks, instead of guessing.

| Desktop | Mobile |
|---|---|
| <img src="docs/images/review-desk-desktop.png" alt="Desktop review desk: task queue on the left, source documents in the middle, prepared fields on the right, linked by a line to the source" width="640"> | <img src="docs/images/review-desk-mobile.png" alt="Mobile review desk: account summary, task queue and an uncertain field with its source lines" width="200"> |

Every name, number, price and document shown is fictional.

## Run it

On Ubuntu (tried on 24.04 under WSL2):

```bash
git clone https://github.com/Vinisilva0010/especialista-assistido.git
cd especialista-assistido
./scripts/dev.sh
```

The one command `./scripts/dev.sh` builds the app, starts it on your machine only and prints the URL (`http://127.0.0.1:8787`). It needs Rust and a C compiler; if either is missing, it prints the exact command to install it. The first build downloads pinned dependencies.

| Need | Command |
|---|---|
| Use another port | `PORT=8788 ./scripts/dev.sh` |
| Delete local state, including signatures and eval cases | `./scripts/dev.sh --reset` |

## How it works

1. A queue holds five synthetic tasks. Each has a plan card, an authorization slip, a signed attendance list and a contract price table.
2. Fixed rules prepare 15 fields. Each value cites its document and line. A field is **checked**, **uncertain**, **divergent** or **pending** (no proof, left blank).
3. A person approves, corrects or rejects each field. Approving a divergence takes a written reason. A correction reruns the checks that depend on it.
4. The person types their name and role, accepts responsibility and signs. Only then can the guide be downloaded.
5. Corrections and rejections become eval cases, and each task shows its account: time, cost and correction count.

## What is real

- Deterministic extraction and cross-checks over labeled text (rules in [decision 0001](docs/decisoes/0001-validacao-desenho.md)).
- Source per value, states, review, signature and local export.
- Refusal to export without a signature that still matches the documents, values and decisions.
- Eval cases from corrections, and measured active review time.
- A warning for instruction-like text inside a document. Document text is never executed or obeyed.

## What is mock or simulated

| Item | Reality |
|---|---|
| Patients, clinic, health plan, codes, prices, professionals | Invented |
| The four input documents | Hand-made text files in [`fixtures/synthetic`](fixtures/synthetic) |
| 8 minutes to prepare a guide by hand | A guess, not measured |
| BRL 25 per hour clerk cost | A guess, not measured |
| "Saved" amount in the app | Calculated from those two guesses |
| Reviewer identity | Typed in, not verified |
| Due dates in the queue | Invented |

**Not built at all:** OCR, photos, PDFs or handwriting; any language model; submission to a health plan; integration with clinic software; login.

## Proof and tests

```bash
bash scripts/check.sh   # format, lint, tests, release build, local eval cases
```

| Test file | Tests | What it holds in place |
|---|---|---|
| [`tests/preparation.rs`](tests/preparation.rs) | 8 | Expected states of the five tasks, sources that match their lines, blank fields without proof, mismatches and tricky edits not passing as fully checked |
| [`tests/review.rs`](tests/review.rs) | 21 | No export without a signature, stale approvals voided, changed documents blocked, corrections rechecked, 400 random decision sequences |
| [`tests/server.rs`](tests/server.rs) | 1 | Foreign host names and cross-site requests refused, oversized and stalled requests handled |

The browser check runs the real interface at desktop and mobile sizes and saves screenshots to `screenshots/`. It needs [uv](https://docs.astral.sh/uv/) and a built release (`check.sh` builds it):

```bash
uv run --with playwright==1.55.0 playwright install chromium   # first time only
uv run --with playwright==1.55.0 python scripts/visual_gate.py
```

There is no CI: these checks run locally.

**Independent review.** Read-only AI reviewer agents, not outside people, attacked the build and managed to sign wrong guides, including overbilled ones. The reproduced paths were fixed with regression tests. The last three fixes were not rechecked by a reviewer. Details in the [final report](docs/final-report.md).

## Limits

- "Checked" means: passed these rules on this synthetic text layout. Free text can still say something the rules miss.
- No person has been timed, so it is unproven that reviewing is faster than preparing by hand.
- On the guessed numbers, time saved is worth at most about BRL 3 per guide. That is too little to sell on its own; the case depends on avoiding denied claims, which has not been measured.
- No login: any program running as your user can reach the desk. The signature is an integrity check, not a legal digital signature.
- No per-task deletion, automatic expiry or de-identified eval cases. All three are required before real data. See [SECURITY.md](SECURITY.md).

## Next validation step

**Talk to physiotherapy clinics before building more.** No clinic has been contacted yet. Ask first whether their software already compares the guide with the signed attendance list and the authorization balance.

- [Conversation script (PT-BR, customer-facing)](docs/pilot/conversation-script.pt-BR.md)
- [Pilot package](docs/pilot/package.md)

**Continue if** 3 clinics describe the same costly problem with a recent example, 1 commits in writing with a date or pays for a pilot, and review takes under 3 minutes per guide on their layouts. **Stop or switch if** their software already does this, review is not clearly faster, or a wrong "checked" value reaches a signed guide.

## More

- [Niche comparison, rules and contracts](docs/decisoes/0001-validacao-desenho.md)
- [90-second demo script](docs/demo-90s.md)

Origin: YC Winter 2027 request for startups, "The $15-an-Hour Expert". This project is not affiliated with or endorsed by Y Combinator.
