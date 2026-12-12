#!/usr/bin/env bash
set -euo pipefail
src=$(cd "$(dirname "$0")" && pwd)
folder=$(mktemp -d)
trap 'rm -r "$folder"' EXIT
javac --release 17 -Xlint:all -Werror -d "$folder" "$src/app/src/io/laros/host"/{Ports,GuestDisk}.java "$src/tests/HostTest.java"
java -ea -cp "$folder" io.laros.host.HostTest "$folder" "$@"
python3 -B "$src/tests/check.py"
