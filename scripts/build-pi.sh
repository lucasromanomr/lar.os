#!/usr/bin/env bash
# Builds a Raspberry Pi 5 (arm64) release of LarOS on a development machine.
#
#   scripts/build-pi.sh
#
# Produces dist/lar-<version>-aarch64.tar.gz and its .sha256. The archive holds
# one folder, lar-<version>-aarch64/, with:
#   bin/lar            the server, cross-compiled with cargo-zigbuild (glibc)
#   web/               the built web UI
#   lar.service        systemd unit
#   lar.env.example    trial-mode settings
#   install.sh         installer (run on the Pi as root)
#   uninstall.sh       remover
#   backup-homeio.sh   Home io backup, required before installing next to it
#   INSTALL.md         docs/features/install.md
#   VERSION            version and git commit
#
# Never build on the Pi (AGENTS.md section 11). Needs Rust (rust-toolchain.toml),
# Node/npm, zig and cargo-zigbuild; the last two are installed when missing.
set -euo pipefail
cd "$(dirname "$0")/.."

TARGET=aarch64-unknown-linux-gnu
say() { printf '\n== %s\n' "$*"; }
fail() { echo "error: $*" >&2; exit 1; }

ensure_tools() {
  command -v npm >/dev/null || fail "npm not found (install Node.js)"
  if ! command -v zig >/dev/null && ! python3 -c 'import ziglang' 2>/dev/null; then
    say "installing zig (Python package ziglang)"
    python3 -m pip install --user ziglang
  fi
  if ! command -v cargo-zigbuild >/dev/null; then
    say "installing cargo-zigbuild"
    cargo install cargo-zigbuild --locked
  fi
  rustup target add "$TARGET" >/dev/null
}

VERSION=$(sed -nE '/^\[workspace\.package\]/,/^\[/ s/^version = "(.*)"/\1/p' Cargo.toml)
[[ -n $VERSION ]] || fail "no version in [workspace.package] of Cargo.toml"
NAME="lar-$VERSION-aarch64"
STAGE="dist/$NAME"

ensure_tools

say "web UI"
(cd web && npm ci --no-audit --no-fund && npm run build)

say "server for $TARGET"
cargo zigbuild --release --locked --target "$TARGET" -p lar-server
BIN="target/$TARGET/release/lar"
# ELF e_machine 0xb7 = AArch64: refuse to ship a binary for the wrong CPU.
[[ $(od -An -tx1 -j18 -N1 "$BIN" | tr -d ' ') == b7 ]] || fail "$BIN is not an arm64 binary"

say "packing $NAME"
rm -rf "$STAGE" "dist/$NAME.tar.gz" "dist/$NAME.tar.gz.sha256"
mkdir -p "$STAGE/bin"
install -m 755 "$BIN" "$STAGE/bin/lar"
cp -R web/dist "$STAGE/web"
install -m 644 deploy/lar.service deploy/lar.env.example "$STAGE/"
install -m 755 deploy/install.sh deploy/uninstall.sh scripts/backup-homeio.sh "$STAGE/"
install -m 644 docs/features/install.md "$STAGE/INSTALL.md"
printf '%s %s\n' "$VERSION" "$(git rev-parse --short HEAD 2>/dev/null || echo unknown)" >"$STAGE/VERSION"
# Files in the archive belong to root. GNU tar (Linux) and bsdtar (macOS) spell
# that differently; COPYFILE_DISABLE keeps macOS's ._ metadata files out.
if [[ $(tar --version 2>/dev/null) == *"GNU tar"* ]]; then
  OWNER=(--owner=0 --group=0)
else
  OWNER=(--uid 0 --gid 0 --uname root --gname root)
fi
COPYFILE_DISABLE=1 tar -C dist "${OWNER[@]}" -czf "dist/$NAME.tar.gz" "$NAME"
# Same "hash  name" line from coreutils (Linux) or shasum (macOS).
if command -v sha256sum >/dev/null; then SHA256=(sha256sum); else SHA256=(shasum -a 256); fi
(cd dist && "${SHA256[@]}" "$NAME.tar.gz" >"$NAME.tar.gz.sha256")
rm -rf "$STAGE"

echo
ls -lh "dist/$NAME.tar.gz" "$BIN" | awk '{print $5, $9}'
echo "built dist/$NAME.tar.gz"
