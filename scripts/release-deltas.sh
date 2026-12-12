#!/usr/bin/env bash
# Prefer the previous release on this channel. A first stable can follow its own beta.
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
    field = r"(0|[1-9][0-9]*)"
    parts = re.fullmatch(rf"{field}\.{field}\.{field}(?:-beta\.{field})?", version)
    if not parts:
        return ()
    return (*map(int, parts.groups()[:3]), parts[4] is None, int(parts[4] or 0))

target = sys.argv[1]
current = number(target)
if not current:
    sys.exit("Invalid target version")
with open(sys.argv[2]) as stream:
    releases = json.load(stream)
options, fallback = [], []
for release in releases:
    tag = release["tagName"]
    if not tag.startswith("v"):
        continue
    version = tag[1:]
    candidate = number(version)
    if not candidate or candidate >= current:
        continue
    if "-beta." in target or ("-beta." not in version and not release["isPrerelease"]):
        options.append(version)
    elif release["isPrerelease"] and version.startswith(target + "-beta."):
        fallback.append(version)
print(max(options or fallback, key=number, default=""))
PY
)
[[ -n $previous ]] || { echo "No previous release"; exit 0; }
for arch in x86_64 aarch64; do
  name="lar-$previous-$arch.tar.gz"
  gh release download "v$previous" --dir "$scratch" --pattern "$name" --pattern "$name.sha256"
  python3 scripts/package-delta.py "$scratch/$name" "dist/lar-$version-$arch.tar.gz"
done
