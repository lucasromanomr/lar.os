#!/usr/bin/env bash
# Exercise the publisher and the Rust HTTP client together with throwaway packages.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
(
  cd "$root"
  mkdir -p installed/bin installed/web/assets
  head -c 131072 /dev/urandom > installed/bin/lar
  echo 'Shared assets' > installed/web/assets/base.js
  echo 'First version' > installed/web/index.html
  for v in 1.0.0 1.1.0; do
    name="lar-$v-x86_64"
    cp -R installed "$name"
    echo "$v" >> "$name/web/index.html"
    if [[ $v == 1.0.0 ]]; then cp "$name/web/index.html" installed/web/index.html; fi
    tar -cf - "$name" | gzip -n -6 > "$name.tar.gz"
    sha256sum "$name.tar.gz" > "$name.tar.gz.sha256"
  done
)
python3 scripts/package-delta.py "$root/lar-1.0.0-x86_64.tar.gz" "$root/lar-1.1.0-x86_64.tar.gz"
LAR_DELTA_TEST_ROOT="$root" cargo test --locked -p lar-infrastructure --lib differential_download_and_fallback -- --ignored
