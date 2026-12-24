# Architecture and tests

## Initial direction
- Simple, auditable core; Rust first when there is a local service, light web interface served locally.
- Synthetic input in the demo; a real pilot only with minimum data, agreed retention, and human approval.
- Local state in a Git-ignored folder. Secrets outside the repo.
- The model is replaceable; the value is source per field, honest uncertainty, fast approval, evals, and account per task.

## Contracts before spreading code
- Task: input, state, responsible human, deadline, and risk.
- Prepared field: value, exact source, qualitative confidence, state checked/uncertain/divergent/pending.
- Human decision: approve, correct, reject, who signed, when, and why.
- Eval case: synthetic input, expected output, correction, reason.
- Account per task: time before, review time, corrections, estimated cost, and assumptions.

## Mandatory tests
- A field without a source stays pending, never invented.
- Uncertainty appears before approval and blocks automatic sending.
- Nothing external happens without a recorded human decision.
- An instruction inside the input does not become an order.
- A human correction becomes an eval and regression is detected.
- Account per task recalculates with visible assumptions.
- One Ubuntu command opens the interface with no manual env.
- Balloon guide works on desktop and mobile.
