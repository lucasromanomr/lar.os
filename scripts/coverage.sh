#!/usr/bin/env bash
# Coverage reports for both suites (see docs/testing.md). Slow: the server is rebuilt with
# instrumentation. Not part of scripts/ci.sh; the web floor is enforced by `npm run coverage`.
#   server: <target>/llvm-cov/html/index.html and <target>/llvm-cov/lcov.info
#   web:    web/coverage/index.html and web/coverage/lcov.info
set -euo pipefail
cd "$(dirname "$0")/.."

if ! cargo llvm-cov --version >/dev/null 2>&1; then
  echo "✗ cargo-llvm-cov is missing: rustup component add llvm-tools-preview && cargo install cargo-llvm-cov --locked"
  exit 1
fi
target="${CARGO_TARGET_DIR:-target}"
# Test-only code (route tests, fake ports) is not what is being measured.
ignore='(/(crates|libs)/[^/]+/tests/|/fakes?(_[a-z_]+)?\.rs$)'

cargo llvm-cov clean --workspace
cargo llvm-cov --workspace --locked --no-report
cargo llvm-cov report --ignore-filename-regex "$ignore" --html
cargo llvm-cov report --ignore-filename-regex "$ignore" --lcov --output-path "$target/llvm-cov/lcov.info"
cargo llvm-cov report --ignore-filename-regex "$ignore" --summary-only | tail -1

if [[ -f web/package.json ]]; then
  (cd web && { [[ -d node_modules ]] || npm ci --no-audit --no-fund; } && npm run coverage)
fi
echo "✓ server: $target/llvm-cov/html/index.html   web: web/coverage/index.html"
