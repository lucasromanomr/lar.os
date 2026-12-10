#!/usr/bin/env bash
# Fast feedback: the server tests, then the web tests. No fmt, clippy, coverage or build;
# scripts/ci.sh runs everything a PR must pass. Extra arguments go to `cargo test`.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo test --workspace --locked "$@"
if [[ -f web/package.json ]]; then
  (cd web && { [[ -d node_modules ]] || npm ci --no-audit --no-fund; } && npm test)
fi
echo "✓ server and web tests passed"
