#!/usr/bin/env bash
# Build optional patches against the most recent earlier release on this channel.
set -euo pipefail
cd "$(dirname "$0")/.."
version=${1:?target version required}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-beta\.[0-9]+)?$ ]]
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
gh release list --limit 50 --exclude-drafts --json tagName,isPrerelease > "$scratch/releases.json"
previous=$(python3 - "$version" "$scratch/releases.json" <<'PY'
import json, re, sys

def number(version):
    parts = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)(?:-beta\.(\d+))?", version)
    if not parts:
        return ()
    return (*map(int, parts.groups()[:3]), parts[4] is None, int(parts[4] or 0))

current = number(sys.argv[1])
with open(sys.argv[2]) as stream:
    releases = json.load(stream)
options = [r["tagName"][1:] for r in releases if r["tagName"].startswith("v")
           and ("-beta." in sys.argv[1] or not r["isPrerelease"])]
print(max((v for v in options if () < number(v) < current), key=number, default=""))
PY
)
[[ -n $previous ]] || { echo "No previous release"; exit 0; }
for arch in x86_64 aarch64; do
  name="lar-$previous-$arch.tar.gz"
  gh release download "v$previous" --dir "$scratch" --pattern "$name" --pattern "$name.sha256"
  python3 scripts/package-delta.py "$scratch/$name" "dist/lar-$version-$arch.tar.gz"
done
