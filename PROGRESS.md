# Progress

- Phase 0 done (docs/decisoes/0001-validacao-desenho.md): niche for the MVP is physiotherapy clinic billing, one SP/SADT session guide. Independently reviewed; findings applied.
- Open item for the pilot (not for the synthetic build): pilot access is unconfirmed and the continue criteria are not met (0 conversations). The owner should confirm one clinic before any pilot.
- Phase 1 done: ./scripts/dev.sh serves 5 synthetic tasks from a persisted queue.
- Phase 2 done: rules R1-R10 prepare 15 fields with a source each; seeded-state tests in tests/preparation.rs.
- Phase 3 engine done: approve, correct, reject, sign, export, eval cases and account per task (tests/review.rs).
- Phases 3-4 interface done: review desk, balloon guide, account strip; visual gate passed (scripts/visual_gate.py).
- Independent security and adversarial reviews done; reproduced false OKs and approval bypasses fixed with regression tests.
- Pilot gates not built: per-task deletion and expiry, de-identified evals, reviewer login, timing a real person.
- Phase 5 done: demo script, pilot package, docs/final-report.md. PR #1 merged by the owner on 2026-12-24; README front page is in a follow-up PR.\n- Last review findings R1-R3 fixed with tests, not independently rechecked.\n- Next (owner): one clinic conversation before any more product work.
- Working branch: feat/especialista-assistido-mvp.
- Blockers: none for the synthetic build.
