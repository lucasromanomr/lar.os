#!/usr/bin/env bash
# Download authenticated Android packages with a private apt state. Nothing is installed.
set -euo pipefail
src=$(cd "$(dirname "$0")" && pwd)
mkdir -p "${1:?pass a new work directory}"
work=$(realpath "$1")
case "$work" in *[!a-zA-Z0-9_./-]*) echo "Use a plain path for apt" >&2; exit 1;; esac
mkdir "$work/termux"
cd "$work/termux"
mkdir empty keys archives archives/partial lists lists/partial
touch status
revision=1e6ed3cb18671944a9fc546e1f0febb84a0a848f
(
    cd keys
    while read -r hash key; do
        curl --proto '=https' -fsSL --retry 3 \
            "https://raw.githubusercontent.com/termux/termux-packages/$revision/packages/termux-keyring/$key" \
            -o "$key"
    done <"$src/termux-keys.sha256"
    sha256sum --check "$src/termux-keys.sha256"
    cat ./*.gpg >../termux.gpg
)
cat >termux.list <<LIST
deb [arch=aarch64 signed-by=$PWD/termux.gpg] https://packages.termux.dev/apt/termux-main stable main
LIST
cat >apt.conf <<CONF
Dir::Etc::parts "$PWD/empty";
Dir::Etc::main "-";
Dir::Etc::sourcelist "$PWD/termux.list";
Dir::Etc::sourceparts "$PWD/empty";
Dir::Etc::preferences "-";
Dir::Etc::preferencesparts "$PWD/empty";
Dir::State "$PWD";
Dir::State::status "$PWD/status";
Dir::State::lists "$PWD/lists";
Dir::Cache "$PWD";
Dir::Cache::archives "$PWD/archives";
Dir::Log "$PWD";
APT::Architecture "aarch64";
APT::Architectures { "aarch64"; };
Acquire::Languages "none";
Acquire::Retries "2";
Acquire::Max-ValidTime "604800";
CONF
export APT_CONFIG="$PWD/apt.conf"
apt-get --error-on=any update
apt-get --download-only --no-install-recommends --yes install dtc glib libandroid-shmem libandroid-sysv-semaphore libiconv libpixman libslirp zlib termux-licenses
cp "$work"/output/laros-qemu_*_aarch64.deb archives/
(
    cd archives
    sha256sum ./*.deb >../packages.sha256
    for package in ./*.deb; do
        dpkg-deb --extract "$package" ../unpacked
    done
)
python3 -B "$src/termux_stage.py" "$work"
cp "$work/recipes/packages/laros-qemu/build.sh" "$work/runtime-notices/emulator-recipe.sh"
python3 - "$work/runtime-notices/inventory.json" <<'PYTHON'
import json, sys
entries = json.load(open(sys.argv[1]))
packages = {item["package"] for item in entries}
if "laros-qemu" not in packages or packages.intersection({
    "jack2", "libdb", "alsa-lib", "pulseaudio", "openssl", "libcurl", "libssh", "libspice-server",
}):
    raise SystemExit("Unexpected emulator dependencies")
PYTHON
