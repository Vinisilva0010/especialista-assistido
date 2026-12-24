# Assisted Specialist

Prepares a physiotherapy clinic's SP/SADT session guide from four documents, shows the source line of every value, marks what it cannot prove, and lets a person approve, correct or reject and sign. Nothing is sent, filed or charged.

Origin: YC Winter 2027, The $15-an-Hour Expert.

**State:** local MVP on synthetic data. No clinic has used it; pilot access is unconfirmed.

## Run (Ubuntu)

```bash
./scripts/dev.sh
```

It builds, starts on `http://127.0.0.1:8787` and prints the URL. Use `PORT=8788 ./scripts/dev.sh` for another port and `./scripts/dev.sh --reset` to delete local state (signatures and eval cases included).

## What is real and what is not

| Real | Not built |
|---|---|
| Deterministic rules over labeled text, source per value | OCR, photos, PDFs, handwriting |
| Review, signature, local export, eval cases, account per task | Language model |
| Refusal to export without a matching signature | Submission to any health plan |
| | Login, per-task deletion, expiry |

All people, the clinic, the plan, codes and prices are fictional. Times and hourly cost in the account are guesses.

## Check

```bash
bash scripts/check.sh                                              # format, lint, tests, build, eval cases
uv run --with playwright==1.55.0 python scripts/visual_gate.py     # browser flow and screenshots
```

## Read more

- [Niche choice, rules and contracts](docs/decisoes/0001-validacao-desenho.md)
- [90-second demo](docs/demo-90s.md)
- [Pilot package](docs/pilot/package.md)
- [Final report](docs/final-report.md)
