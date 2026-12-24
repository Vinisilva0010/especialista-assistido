#!/usr/bin/env bash
# One command: build if needed, start the local review desk with synthetic data.
set -euo pipefail
cd "$(dirname "$0")/.."

if ! command -v cargo >/dev/null 2>&1; then
  if [ -x "$HOME/.cargo/bin/cargo" ]; then
    PATH="$HOME/.cargo/bin:$PATH"
  else
    echo "Rust is not installed. Run: sudo snap install rustup --classic && rustup default stable && ./scripts/dev.sh"
    exit 1
  fi
fi
if ! command -v cc >/dev/null 2>&1; then
  echo "A C linker is missing. Run: sudo apt-get install -y build-essential && ./scripts/dev.sh"
  exit 1
fi

if [ "${1:-}" = "--reset" ]; then
  rm -rf .data
  echo "Local demo state deleted."
fi

echo "Building (the first run downloads pinned dependencies)..."
if ! cargo build --release --locked --quiet; then
  echo "Build failed. Check your network connection, then run: cargo build --release --locked"
  exit 1
fi
exec ./target/release/assisted-specialist
