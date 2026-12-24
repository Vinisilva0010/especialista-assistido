# Agents and skills — how to use them

A skill is a procedure the agent loads when needed. A subagent is a worker in a separate context that returns a short summary. CLAUDE.md holds only short, always-true rules.

Tricks that matter:
- Short subagent description with a clear trigger, because it always consumes context.
- Minimum tools per role: a reviewer without Edit/Write cannot erase evidence or fix its own finding.
- One writer at a time; read-only reviewers may run in parallel when independent.
- The reviewer does not see the author's reasoning; it sees the contract, diff, tests, and evidence.
- Short handoff and state in files, not a giant conversation.
- Verification skill: run the real app, screenshot, look, and fix before calling it done.
- Feature map and instruction evals: an instruction that fails twice becomes a checklist/test.
- Model by risk: cheap explores/tests, strong decides architecture/security/adversarial review.

Roles: cto-arquitetura, produto-validacao, tech-lead-contratos, construtor, designer-interface, seguranca-privacidade, qa-evals, revisor-adversario.
Skills: especialista-assistido-core, fonte-por-campo, incerteza-sem-chute, aprovacao-humana, eval-correcao-humana, direcao-arte-mesa-conferencia, gate-visual, economia-credito-handoff, validacao-piloto.
