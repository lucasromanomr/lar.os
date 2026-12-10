#!/usr/bin/env bash
# Every check a PR must pass, run locally (GitHub Actions is manual-only for now).
set -euo pipefail
cd "$(dirname "$0")/.."

cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
scripts/check-architecture.sh
git diff --exit-code -- web/src/api/generated || { echo "✗ commit the regenerated web/src/api/generated files"; exit 1; }
untracked=$(git ls-files --others --exclude-standard -- web/src/api/generated)
[[ -z "$untracked" ]] || { echo "✗ add the new generated types to the commit:"; echo "$untracked"; exit 1; }
if [[ -f web/package.json ]]; then
  (cd web && npm ci --no-audit --no-fund && npm run check && npm run build)
fi
echo "✓ all checks passed"
