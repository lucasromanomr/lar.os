#!/usr/bin/env bash
# Build a UI-only revision. Publication is a separate, manual release-owner action.
set -euo pipefail
cd "$(dirname "$0")/.."
revision=${1:-}
if [[ $# != 1 || ! $revision =~ ^[1-9][0-9]{0,9}$ ]] || ((revision > 4294967295)); then
  echo "usage: scripts/build-web-ota.sh <positive revision>" >&2
  exit 2
fi
version=$(node -p 'require("./web/package.json").version')
server=$(sed -nE '/^\[workspace\.package\]/,/^\[/ s/^version = "(.*)"/\1/p' Cargo.toml)
[[ $version == "$server" && $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9.-]+)?$ ]] || {
  echo "server and UI versions must agree" >&2
  exit 1
}
name="lar-$version-web.$revision"
mkdir -p dist
stage=$(mktemp -d dist/.ota.XXXXXXXX)
trap 'rm -rf "$stage"' EXIT
(cd web && npm ci --no-audit --no-fund && VITE_MOCK=0 npm run build)
cp -R web/dist "$stage/$name"
printf '%s %s\n' "$version" "$revision" >"$stage/$name/lar-web-version.txt"
COPYFILE_DISABLE=1 tar -C "$stage" -czf "$stage/$name.tar.gz" "$name"
(( $(wc -c <"$stage/$name.tar.gz") <= 32 * 1024 * 1024 )) || { echo "web package too large" >&2; exit 1; }
if command -v sha256sum >/dev/null; then hash=(sha256sum); else hash=(shasum -a 256); fi
(cd "$stage" && "${hash[@]}" "$name.tar.gz" >"$name.tar.gz.sha256")
mv "$stage/$name.tar.gz" "$stage/$name.tar.gz.sha256" dist/
echo "Built dist/$name.tar.gz and its checksum. Verify compatibility before publication."
