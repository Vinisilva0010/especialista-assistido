# Progress

- Phase 0 done (docs/decisoes/0001-validacao-desenho.md): niche for the MVP is physiotherapy clinic billing, one SP/SADT session guide. Independently reviewed; findings applied.
- Open item for the pilot (not for the synthetic build): pilot access is unconfirmed and the continue criteria are not met (0 conversations). The owner should confirm one clinic before any pilot.
- Phase 1 done: ./scripts/dev.sh serves 5 synthetic tasks from a persisted queue.
- Phase 2 done: rules R1-R10 prepare 15 fields with a source each; seeded-state tests in tests/preparation.rs.
- Phase 3 engine done: approve, correct, reject, sign, export, eval cases and account per task (tests/review.rs).
- Next: review desk interface and visual gate.
- Working branch: feat/especialista-assistido-mvp.
- Blockers: none for the synthetic build.
