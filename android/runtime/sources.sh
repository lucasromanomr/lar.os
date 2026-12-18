#!/usr/bin/env bash
# Fetch all upstream and Debian files for the exact emulator source packages.
set -euo pipefail
lock=$(realpath "$(dirname "$0")/sources.sha256")
dest=${1:?pass a source archive destination}
mkdir -p "$dest"
cd "$dest"
while read -r checksum path; do
    if ! echo "$checksum  $path" | sha256sum --check --status 2>/dev/null; then
        curl --proto '=https' --fail --show-error --location --retry 3 --create-dirs \
            "https://deb.debian.org/debian/$path" -o "$path"
        echo "$checksum  $path" | sha256sum --check
    fi
done <"$lock"
sha256sum --check --quiet "$lock"
