#!/usr/bin/env bash
# Fresh private disk for the server embedded in this app build.
set -euo pipefail
src=$(cd "$(dirname "$0")" && pwd)
mkdir -p "${1:?pass a work directory}"
work=$(realpath "$1")
python3 -B "$src/../packages.py" "$src/packages.json" "$work/debs" "$work/root"
cd "$work"
name=lar-0.3.4-aarch64.tar.gz
if [[ ! -f lar.tar.gz ]]; then
    curl --proto '=https' -fsSL --retry 3 "https://github.com/lucasromanomr/lar.os/releases/download/v0.3.4/$name" -o lar.tar.gz
fi
echo '209c3bbb04de14127c0e5adbadc2bdd79ed2a6c9ee9078e88ec2a8f43bc54253  lar.tar.gz' | sha256sum --check
"$src/assemble.sh" "$work"
gzip -1n -c guest.img > assets/disk.gz
python3 -B "$src/notices.py" "$work"
