#!/usr/bin/env bash
# Exercise the publisher and the Rust HTTP client together with throwaway packages.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
(
  # Stop at the first download so selection is tested without a token or network.
  gh() {
    case "$1 $2" in
      'release list') cat <<'JSON'
[
  {"tagName":"v0.2.0","isPrerelease":false},
  {"tagName":"v0.2.0-beta.2","isPrerelease":true},
  {"tagName":"v0.2.0-beta.6","isPrerelease":true},
  {"tagName":"v0.2.0-beta.09","isPrerelease":true},
  {"tagName":"0.2.0-beta.8","isPrerelease":true},
  {"tagName":"v0.1.0-beta.9","isPrerelease":true},
  {"tagName":"v0.1.0-beta.10","isPrerelease":true},
  {"tagName":"v0.2.1-beta.1","isPrerelease":true},
  {"tagName":"v1.0.0","isPrerelease":false}
]
JSON
        ;;
      'release download') echo "$3"; exit 0 ;;
      *) exit 1 ;;
    esac
  }
  export -f gh
  previous() {
    local actual
    actual=$(bash scripts/release-deltas.sh "$1")
    [[ $actual == "$2" ]] || { echo "For $1 expected $2, got $actual" >&2; exit 1; }
  }
  previous 0.2.0 v0.2.0-beta.6
  previous 0.2.1 v0.2.0
  previous 0.2.0-beta.6 v0.2.0-beta.2
  previous 0.2.1-beta.1 v0.2.0
  previous 0.1.0 v0.1.0-beta.10
  previous 0.1.1 "No previous release"
)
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
