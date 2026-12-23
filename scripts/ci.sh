#!/usr/bin/env bash
# Every check a PR must pass. Run it locally before opening a PR; GitHub Actions
# runs the same script (.github/workflows/ci.yml) once the repository is public.
#
#   scripts/ci.sh          server, web and installer fixtures (the default)
#   scripts/ci.sh server   Rust: cargo-deny, fmt, clippy, tests, architecture, migrations, generated types
#   scripts/ci.sh web      TypeScript, lint, UI coverage and production build
#   scripts/ci.sh backups  integration tests against real restic and local rclone
#   scripts/ci.sh backup-recovery  HTTP recovery between two trials with real restic
#   scripts/ci.sh docker   install, settings, failed image tag, rollback and removal on real Docker
#   scripts/ci.sh installer  installer and site fixtures (after installing web dependencies)
#   scripts/ci.sh uploads  HTTP uploads and a non-root reader on real Docker
set -euo pipefail
cd "$(dirname "$0")/.."

part=${1:-all}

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
  bash scripts/check-ci-areas.sh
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
  python3 -B scripts/check-public-copy.py
  python3 -B scripts/test-store-directory.py
  (cd web && npm ci --no-audit --no-fund && npm run check && npm run build)
}

installer() {
  bash scripts/check-docker-preparation.sh
  bash scripts/check-trial-installer.sh
  bash scripts/check-install-readiness.sh
  node scripts/check-site-markdown.mjs
  node --test scripts/check-site-install-prompt.mjs scripts/check-site-cloudflare-callback.mjs
}

http_integration() {
  cargo build --locked -p lar-server
  python3 -B "scripts/$1" "${CARGO_TARGET_DIR:-target}/debug/lar"
}

case $part in
  all) server; web; installer ;;
  server) server ;;
  web) web ;;
  installer) installer ;;
  uploads)
    http_integration smoke-household.py
    http_integration smoke-http-uploads.py
    ;;
  backups)
    restic version
    rclone version
    umask 077
    cargo test --locked -p lar-infrastructure --lib backups:: -- --ignored
    ;;
  backup-recovery)
    restic version
    http_integration smoke-backup-recovery.py
    ;;
  docker)
    docker info --format '{{.ServerVersion}}'
    docker compose version
    cargo test --locked -p lar-infrastructure --lib bundled_compose_config -- --ignored
    cargo test --locked -p lar-server --test apps_docker --test apps_advanced_docker -- --ignored
    http_integration smoke-app-activity.py
    ;;
  *) echo "usage: $0 [all|server|web|backups|backup-recovery|docker|installer|uploads]" >&2; exit 2 ;;
esac
echo "✓ all checks passed ($part)"
