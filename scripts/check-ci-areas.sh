#!/usr/bin/env bash
set -euo pipefail
selector=$(cd "$(dirname "$0")" && pwd)/ci-areas.sh
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
cd "$scratch"
git init --quiet --initial-branch=main
git config user.name 'CI fixture'
git config user.email 'ci-fixture@example.invalid'
mkdir -p web/src
touch web/src/existing.css
git add .
git commit --quiet -m 'Create fixture base'
base=$(git rev-parse HEAD)

check() {
  local expected actual
  expected=$(printf '%s\n' "backups=$1" "docker=$2" "design=$3" "installer=$4" "uploads=$5" "browser=$6" "web_ota=${8:-false}")
  actual=$(bash "$selector" "$7")
  if [[ $actual != "$expected" ]]; then
    printf 'Expected:\n%s\nGot:\n%s\n' "$expected" "$actual" >&2
    exit 1
  fi
}

change() {
  git reset --hard --quiet "$base"
  mkdir -p "$(dirname "$1")"
  touch "$1"
  git add "$1"
  git commit --quiet -m 'Add a fixture path'
}

change 'docs/New guide.md'
check false false false false false false "$base"
change crates/infrastructure/src/backups/restore.rs
check true false false false false false "$base"
change crates/infrastructure/src/store/projects/media.yaml
check false true false false false false "$base"
change web/src/apps/store/directory.json
check false true true false false true "$base"
change web/src/i18n/store-projects.json
check false true true false false true "$base"
change crates/server/tests/apps_docker.rs
check false true false false false false "$base"
change scripts/smoke-app-activity.py
check true true false false false false "$base"
change crates/application/src/apps/app_protection/recover.rs
check true true false false false false "$base"
change scripts/integration_server.py
check true true false false true false "$base"
change crates/infrastructure/src/files/store.rs
check true false false false true false "$base"
change crates/infrastructure/migrations/example.sql
check true true false false true false "$base"
change web/src/design/tokens/layout.css
check false false true false false true "$base"
change crates/api/src/file_requests/create.rs
check false false false false true false "$base"
change crates/application/src/app_access/groups.rs
check false false false false true false "$base"
change web/src/main.tsx
check false false true false false true "$base"
change scripts/check-trial-installer.sh
check false false false true false false "$base"
change scripts/check-docker-preparation.sh
check false false false true false false "$base"
change scripts/backup-legacy.sh
check false false false true false false "$base"
change site/index.html
check false false false true false false "$base"
change crates/infrastructure/src/updates/web_directory.rs
check false false false false false false "$base" true
change scripts/package-delta.py
check false false false false false false "$base" true
change scripts/build-web-ota.sh
check false false false false false false "$base" true
change .github/workflows/ci.yml
check true true true true true true "$base" true

git reset --hard --quiet "$base"
git mv web/src/existing.css moved.txt
git commit --quiet -m 'Move a stylesheet out of the UI'
check false false true false false true "$base"
check true true true true true true '' true
check true true true true true true 'missing-base' true
echo 'CI area selection checks passed.'
