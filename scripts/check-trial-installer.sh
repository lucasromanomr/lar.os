#!/usr/bin/env bash
# Test both migration backup formats and standalone detection without installing.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
mkdir -p "$root"/{bin,web,tools,backup/system}
cp deploy/install.sh deploy/lar.service deploy/lar.env.example "$root"
touch "$root/web/index.html"
cp /bin/true "$root/bin/lar"
printf '#!/bin/sh\nexit 1\n' >"$root/tools/systemctl"
printf '#!/bin/sh\nexit 0\n' >"$root/tools/docker"
chmod +x "$root"/tools/*
export LEGACY_DIR="$root/previous" PATH="$root/tools:$PATH"
trial() {
  bash "$root/install.sh" --dry-run "$@" >"$root/log" 2>&1
}
trial --standalone
grep -q 'dry run finished' "$root/log"
trial --no-homeio
mkdir "$LEGACY_DIR"
if trial --standalone || trial --no-homeio || trial; then
  echo 'A detected installation requires a backup' >&2
  exit 1
fi
(
  cd "$root/backup"
  touch database.dump config.tar.gz system/volumes.txt
  sha256sum ./database.dump ./config.tar.gz ./system/volumes.txt >sums
)
for format in legacy homeio; do
  {
    printf 'lar-backup %s 1\ncreated test\n' "$format"
    cat "$root/backup/sums"
  } >"$root/backup/MANIFEST"
  trial --backup-dir "$root/backup"
  grep -q 'Migration backup verified' "$root/log"
  grep -q 'trial mode' "$root/log"
done
echo changed >>"$root/backup/database.dump"
if trial --backup-dir "$root/backup"; then exit 1; fi
grep -q 'checksums differ' "$root/log"
echo 'Trial installer checks passed.'
