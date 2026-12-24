#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
echo "Checking required setup files..."
for f in CLAUDE.md README.md PROGRESS.md SECURITY.md docs/validacao-desenho.md docs/arquitetura-e-testes.md docs/seguranca-e-credito.md docs/agentes-e-skills.md docs/mapa-funcionalidades.md docs/decisoes/0001-validacao-desenho.md; do
  test -f "$f" || { echo "Missing $f"; exit 1; }
done
test "$(find .claude/agents -name '*.md' | wc -l)" -eq 8 || { echo "Incomplete agents"; exit 1; }
test "$(find .claude/skills -name 'SKILL.md' | wc -l)" -eq 9 || { echo "Incomplete skills"; exit 1; }
if grep -RInE "(BEGIN (RSA|OPENSSH|EC) PRIVATE KEY|api[_-]?key[[:space:]]*=[[:space:]]*[^[:space:]]+)" --exclude-dir=.git .; then
  echo "Possible secret found. Stop and review."
  exit 1
fi
echo "Setup OK. Once code exists, this script must run the milestone tests, build, and lint."
