#!/usr/bin/env bash
# Every check a PR must pass. Run it locally before opening a PR; GitHub Actions
# runs the same script (.github/workflows/ci.yml) once the repository is public.
#
#   scripts/ci.sh          server, then web (the default)
#   scripts/ci.sh server   Rust: cargo-deny, fmt, clippy, tests, architecture, migrations, generated types
#   scripts/ci.sh web      web UI, project site, and installer readiness checks
set -euo pipefail
cd "$(dirname "$0")/.."

part=${1:-all}
case $part in all | server | web) ;; *) echo "usage: $0 [all|server|web]" >&2; exit 2 ;; esac

server() {
  if command -v cargo-deny >/dev/null; then
    cargo deny --locked check advisories licenses bans sources
  elif [[ ${CI:-} == true ]]; then
    echo "cargo-deny is required in CI. Install it with: cargo install cargo-deny --locked" >&2
    return 1
  else
    echo "warning: cargo-deny check skipped. Install it with: cargo install cargo-deny --locked" >&2
  fi
  cargo fmt --check
  cargo clippy --all-targets --locked -- -D warnings
  cargo test --locked
  scripts/check-architecture.sh
  # Two branches can pick the same migration timestamp; sqlx then refuses to start.
  local dupes
  dupes=$(ls crates/infrastructure/migrations | cut -d_ -f1 | sort | uniq -d)
  if [[ -n "$dupes" ]]; then echo "✗ migration versions used twice: $dupes"; exit 1; fi
  # cargo test writes the TypeScript types; they must match what is committed.
  git diff --exit-code -- web/src/api/generated || { echo "✗ commit the regenerated web/src/api/generated files"; exit 1; }
  local untracked
  untracked=$(git ls-files --others --exclude-standard -- web/src/api/generated)
  [[ -z "$untracked" ]] || { echo "✗ add the new generated types to the commit:"; echo "$untracked"; exit 1; }
}

web() {
  (cd web && npm ci --no-audit --no-fund && npm run check && npm run build)
  bash scripts/check-install-readiness.sh
  node scripts/check-site-markdown.mjs
  node --test scripts/check-site-install-prompt.mjs
}

[[ $part == web ]] || server
[[ $part == server ]] || web
echo "✓ all checks passed ($part)"
