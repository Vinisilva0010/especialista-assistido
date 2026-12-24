# Security and credit

## Language and commits — non-negotiable
**Everything in English.** Code identifiers and comments where sensible, UI copy, documentation, commit messages, PR title and body, issues, logs shown to the user, and the final report must all be in English. Portuguese is allowed only when quoting the user or a customer verbatim, or in a clearly labeled PT-BR customer-facing copy file.
**Commit constantly.** Commit after each small verified step, before risky or long work, at every phase gate, and whenever tests pass. Push after each milestone commit. Never accumulate a huge uncommitted diff. Use English imperative commit messages. Update `PROGRESS.md` in the same commit whenever state changes.

## Security
Public repo means public forever. No secrets, keys, passwords, real documents, personal data, or information from another project. Synthetic fixtures only. Official dependencies with pinned versions and a lockfile. No curl | sh. Logs without personal data. Minimum data, agreed short retention, and human approval before any external action.

## Credit
One orchestrator, one builder at a time, read-only reviewers. A subagent only when it isolates noise or creates independent review. Handoff maximum 60 lines. State in files: PROGRESS.md and docs/decisoes. Short agent description; detail in the body. Preload at most 1 skill per subagent. Cheap model for exploration/mechanical QA; strong model only for architecture, security, and milestone adversarial review.
Targeted tests during work; full suite/build at close. Desktop/mobile screenshot at the visual gate. If usage gets tight, checkpoint commit and PROGRESS.md updated.
