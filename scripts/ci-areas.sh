#!/usr/bin/env bash
# Select optional CI checks from the net changes against the pull request base.
set -euo pipefail

base=${1:-}
if [[ -z $base ]] || ! base=$(git rev-parse --verify --end-of-options "$base^{commit}" 2>/dev/null) ||
  ! git merge-base --is-ancestor "$base" HEAD; then
  # Manual runs and incomplete checkouts run every extra check when the PR diff is unavailable.
  printf '%s\n' backups=true docker=true design=true installer=true uploads=true browser=true web_ota=true
  exit
fi

paths=$(mktemp)
trap 'rm -f "$paths"' EXIT
git diff --name-only --no-renames -z "$base" HEAD > "$paths"
backups=false docker=false design=false installer=false uploads=false browser=false web_ota=false

while IFS= read -r -d '' path; do
  case $path in
    .github/workflows/ci.yml | scripts/ci*.sh | scripts/check-ci-areas.sh)
      backups=true docker=true design=true installer=true uploads=true browser=true web_ota=true ;;
    Cargo.* | rust-toolchain.toml | crates/*/Cargo.toml | libs/*/Cargo.toml | \
    crates/*/src/lib.rs | crates/server/src/* | crates/infrastructure/migrations/* | \
    crates/infrastructure/src/db.rs | crates/infrastructure/src/db/*)
      backups=true docker=true uploads=true ;;
  esac
  case $path in
    scripts/protected_update.py | scripts/smoke-app-activity.py | crates/*/src/apps/app_protection* | \
    crates/*/src/apps/update_app*.rs | crates/*/src/apps/*update_points*.rs | \
    crates/*/src/backups/local_backup_sources* | crates/*/src/backups/restic_engine.rs)
      backups=true docker=true ;;
    crates/*/src/backups/* | crates/*/src/files/* | crates/*/src/settings_transfer/* | \
    crates/api/tests/backups.rs | crates/api/tests/settings_transfer.rs | \
    scripts/integration_server.py | scripts/smoke-backup-recovery.py)
      backups=true ;;
  esac
  case $path in
    crates/*/src/files/* | crates/*/src/file_requests/* | crates/*/src/app_access/* | \
    crates/api/src/auth/member_access.rs | crates/api/tests/files.rs | scripts/integration_server.py | \
    scripts/smoke-household.py | scripts/smoke-http-uploads.py)
      uploads=true ;;
  esac
  case $path in
    web/src/i18n/store-*.json | web/src/apps/store/directory.json | \
    crates/*/src/apps/* | crates/*/src/store/* | crates/*/src/docker_space/* | \
    scripts/smoke-app-activity.py | scripts/integration_server.py | \
    crates/server/tests/*docker.rs | crates/server/tests/support/* | libs/compose/*)
      docker=true ;;
  esac
  case $path in
    web/src/* | web/scripts/check-design-system*.mjs | web/package.json | web/package-lock.json)
      design=true ;;
  esac
  case $path in
    web/src/* | web/e2e/* | web/public/* | web/sw/* | web/index.html | web/playwright.config.ts | \
    web/package*.json | web/tsconfig*.json | web/vite.config.ts)
      browser=true ;;
  esac
  case $path in
    crates/*/src/updates/* | crates/api/tests/updates.rs | crates/server/src/updates_wiring.rs | \
    scripts/package-delta.py | scripts/release-deltas.sh | scripts/test-package-delta.sh | .github/workflows/release.yml | \
    scripts/build-web-ota.sh | scripts/build-release.sh | web/index.html | web/vite.config.ts | \
    web/sw/* | web/public/* | web/package*.json)
      web_ota=true ;;
  esac
  case $path in
    deploy/* | scripts/check-trial-installer.sh | scripts/check-docker-preparation.sh | scripts/backup-legacy.sh | \
    site/* | README.md | docs/install.md | docs/features/install.md | docs/features/project-site.md | \
    scripts/check-install-readiness.sh | scripts/check-site-*.mjs | web/package.json | web/package-lock.json)
      installer=true ;;
  esac
done < "$paths"

printf '%s\n' "backups=$backups" "docker=$docker" "design=$design" "installer=$installer" "uploads=$uploads" "browser=$browser" "web_ota=$web_ota"
