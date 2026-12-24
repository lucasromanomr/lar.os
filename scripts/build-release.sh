#!/usr/bin/env bash
# Builds LarOS release archives on a development machine or a CI runner.
#
#   scripts/build-release.sh              both CPUs
#   scripts/build-release.sh aarch64      Raspberry Pi 4/5 and other arm64 machines
#   scripts/build-release.sh x86_64       PCs and mini PCs
#
# For each CPU it writes dist/lar-<version>-<arch>.tar.gz and its .sha256 (the
# names the in-app updater and deploy/get.sh look for, docs/releasing.md).
# Each archive holds one folder, lar-<version>-<arch>/, with:
#   bin/lar            the server, cross-compiled with cargo-zigbuild (glibc)
#   web/               the built web UI
#   lar.service        systemd unit
#   lar.env.example    trial-mode settings
#   install.sh         installer (run on the Pi as root)
#   prepare-docker.sh  optional first-install setup for the Store
#   uninstall.sh       remover
#   backup-legacy.sh   verified backup before migration
#   INSTALL.md         docs/install.md
#   LICENSE.md         license, with LICENSING.md
#   VERSION            version and git commit
#
# Never build on the Pi (AGENTS.md section 11). Needs Rust (rust-toolchain.toml),
# Node/npm, zig and cargo-zigbuild; the last two are installed when missing.
set -euo pipefail
cd "$(dirname "$0")/.."

ARCHES=(aarch64 x86_64)
# Pinned, so a release is built with tools someone chose; bump them in a chore/deps PR.
ZIG=0.17.1
ZIGBUILD=0.25.1
case ${1:-all} in
  all) ;;
  aarch64 | x86_64) ARCHES=("$1") ;;
  *) echo "usage: $0 [all|aarch64|x86_64]" >&2; exit 2 ;;
esac
say() { printf '\n== %s\n' "$*"; }
fail() { echo "error: $*" >&2; exit 1; }

ensure_tools() {
  command -v npm >/dev/null || fail "npm not found (install Node.js)"
  if ! command -v zig >/dev/null && ! python3 -c 'import ziglang' 2>/dev/null; then
    say "installing zig (Python package ziglang)"
    python3 -m pip install --user "ziglang==$ZIG"
  fi
  if ! command -v cargo-zigbuild >/dev/null; then
    say "installing cargo-zigbuild"
    cargo install cargo-zigbuild --version "$ZIGBUILD" --locked
  fi
  local arch
  for arch in "${ARCHES[@]}"; do rustup target add "$arch-unknown-linux-gnu" >/dev/null; done
}

VERSION=$(sed -nE '/^\[workspace\.package\]/,/^\[/ s/^version = "(.*)"/\1/p' Cargo.toml)
[[ -n $VERSION ]] || fail "no version in [workspace.package] of Cargo.toml"
GLIBC=2.31
COMMIT=$(git rev-parse --short HEAD 2>/dev/null || echo unknown)

# Files in the archive belong to root. GNU tar (Linux) and bsdtar (macOS) spell
# that differently; COPYFILE_DISABLE keeps macOS's ._ metadata files out.
if [[ $(tar --version 2>/dev/null) == *"GNU tar"* ]]; then
  OWNER=(--owner=0 --group=0)
else
  OWNER=(--uid 0 --gid 0 --uname root --gname root)
fi
# Same "hash  name" line from coreutils (Linux) or shasum (macOS).
if command -v sha256sum >/dev/null; then SHA256=(sha256sum); else SHA256=(shasum -a 256); fi

# ELF e_machine byte: b7 = AArch64, 3e = x86-64.
elf_machine() { od -An -tx1 -j18 -N1 "$1" | tr -d ' '; }

# Cross-compiles the server for one CPU and packs it with the web UI.
pack() {
  local arch=$1 target=$1-unknown-linux-gnu expected
  case $arch in aarch64) expected=b7 ;; x86_64) expected=3e ;; esac
  local name="lar-$VERSION-$arch" stage="dist/lar-$VERSION-$arch"

  say "server for $target (glibc $GLIBC)"
  # The ".2.31" suffix links against glibc 2.31, so the binary runs on Debian 11,
  # Ubuntu 20.04, Raspberry Pi OS Bullseye and anything newer (docs/install.md).
  cargo zigbuild --release --locked --target "$target.$GLIBC" -p lar-server
  local bin="${CARGO_TARGET_DIR:-target}/$target/release/lar"
  [[ $(elf_machine "$bin") == "$expected" ]] || fail "$bin is not a $arch binary"

  say "packing $name"
  rm -rf "$stage" "dist/$name.tar.gz" "dist/$name.tar.gz.sha256"
  mkdir -p "$stage/bin"
  install -m 755 "$bin" "$stage/bin/lar"
  cp -R web/dist "$stage/web"
  printf '%s 0\n' "$VERSION" >"$stage/web/lar-web-version.txt"
  install -m 644 deploy/lar.service deploy/lar.env.example "$stage/"
  install -m 755 deploy/install.sh deploy/prepare-docker.sh deploy/uninstall.sh scripts/backup-legacy.sh "$stage/"
  install -m 644 docs/install.md "$stage/INSTALL.md"
  install -m 644 LICENSE.md LICENSING.md "$stage/"
  printf '%s %s\n' "$VERSION" "$COMMIT" >"$stage/VERSION"
  COPYFILE_DISABLE=1 tar -C dist "${OWNER[@]}" -cf - "$name" | gzip -n -6 > "dist/$name.tar.gz"
  (cd dist && "${SHA256[@]}" "$name.tar.gz" >"$name.tar.gz.sha256")
  rm -rf "$stage"
  ls -lh "dist/$name.tar.gz" "$bin" | awk '{print $5, $9}'
}

ensure_tools

say "web UI"
(cd web && npm ci --no-audit --no-fund && npm run build)

for arch in "${ARCHES[@]}"; do pack "$arch"; done
echo
echo "built LarOS $VERSION ($COMMIT) for: ${ARCHES[*]} in dist/"
