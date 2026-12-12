#!/usr/bin/env bash
# Fresh private disk for the server embedded in this app build.
set -euo pipefail
src=$(cd "$(dirname "$0")" && pwd)
mkdir -p "${1:?pass a work directory}"
work=$(realpath "$1")
python3 -B "$src/../packages.py" "$src/packages.json" "$work/debs" "$work/root"
cd "$work"
name=lar-0.3.3-aarch64.tar.gz
if [[ ! -f lar.tar.gz ]]; then
    curl --proto '=https' -fsSL --retry 3 "https://github.com/lucasromanomr/lar.os/releases/download/v0.3.3/$name" -o lar.tar.gz
fi
echo '8b0b312e9775247c0719ba4edcfa3c908dcf80ebc0d943b4cf9dc7aad760fe16  lar.tar.gz' | sha256sum --check
"$src/assemble.sh" "$work"
gzip -1n -c guest.img > assets/disk.gz
mkdir -p assets/guest-notices
cp "$src"/{packages.json,sources.sha256,missing-sources.json} assets/guest-notices/
