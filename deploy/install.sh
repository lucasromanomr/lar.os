#!/usr/bin/env bash
# Installs (or upgrades) LarOS from an unpacked release folder, next to Home io.
#
#   sudo ./install.sh --backup-dir <dir>   # Home io present: a verified backup is required
#   sudo ./install.sh --no-homeio          # a machine without Home io
#   ./install.sh --dry-run ...             # print every action, change nothing
#
# Layout it creates (docs/features/install.md):
#   /opt/lar/bin/lar, /opt/lar/web/   program and web UI (replaced on upgrade)
#   /etc/lar/lar.env                  settings (created once, never overwritten)
#   /var/lib/lar/                     database, files root, Samba include (kept)
#   /etc/systemd/system/lar.service   the service
#
# Safe to run again: an upgrade swaps the program and web UI and restarts LarOS;
# settings and data stay as they are.
set -euo pipefail
umask 022

SRC=$(cd "$(dirname "$0")" && pwd)
PREFIX=/opt/lar
CONF_DIR=/etc/lar
DATA_DIR=/var/lib/lar
UNIT=/etc/systemd/system/lar.service
# Where a native Home io 2.0 lives (overridable for tests).
HOMEIO_DIR=${HOMEIO_DIR:-/opt/home-server}
DEFAULT_PORT=3100
BACKUP_HEADER="lar-backup homeio 1"
# Files a usable Home io backup cannot lack (same list as `lar migrate`).
BACKUP_REQUIRED=(./database.dump ./config.tar.gz ./system/volumes.txt)

usage() { echo "usage: sudo $0 (--backup-dir <dir> | --no-homeio) [--dry-run]" >&2; exit 2; }
say() { printf '== %s\n' "$*"; }
fail() { echo "error: $*" >&2; exit 1; }

BACKUP_DIR="" NO_HOMEIO=0 DRY_RUN=0
while [[ $# -gt 0 ]]; do
  case $1 in
    --backup-dir) [[ $# -ge 2 ]] || usage; BACKUP_DIR=$2; shift ;;
    --no-homeio) NO_HOMEIO=1 ;;
    --dry-run) DRY_RUN=1 ;;
    -h | --help) usage ;;
    *) usage ;;
  esac
  shift
done

# Runs a command, or only prints it with --dry-run.
run() {
  if [[ $DRY_RUN -eq 1 ]]; then printf '[dry-run] %s\n' "$*"; else "$@"; fi
}

# --- checks: nothing is changed before all of them pass ----------------------

check_platform() {
  [[ $(uname -s) == Linux ]] || fail "LarOS runs on Linux only"
  local machine elf
  machine=$(uname -m)
  case $machine in aarch64 | arm64) machine=aarch64 ;; x86_64 | amd64) machine=x86_64 ;;
    *) fail "unsupported CPU $machine (arm64 or x86_64 only)" ;; esac
  [[ -x $SRC/bin/lar && -f $SRC/web/index.html && -f $SRC/lar.service ]] ||
    fail "$SRC is not an unpacked LarOS release (bin/lar, web/, lar.service)"
  # ELF e_machine (bytes 18-19): b7 = AArch64, 3e = x86-64.
  elf=$(od -An -tx1 -j18 -N1 "$SRC/bin/lar" | tr -d ' ')
  case $machine:$elf in aarch64:b7 | x86_64:3e) ;;
    *) fail "bin/lar was built for another CPU than this $machine machine" ;; esac
  command -v systemctl >/dev/null || fail "systemd is required"
  command -v curl >/dev/null || fail "curl is required (apt install curl)"
}

check_root() {
  [[ $EUID -eq 0 ]] && return
  [[ $DRY_RUN -eq 1 ]] || fail "run as root (sudo): LarOS installs a system service"
  echo "warning: not root; continuing only because of --dry-run" >&2
}

# Home io 2.0: native install folder, its systemd unit, or its containers.
homeio_present() {
  [[ -e $HOMEIO_DIR ]] && return 0
  systemctl is-active --quiet home-server 2>/dev/null && return 0
  command -v docker >/dev/null &&
    docker ps --format '{{.Names}}' 2>/dev/null | grep -qi homeio
}

# A backup written by backup-homeio.sh: MANIFEST present (written last), the
# right header, the required files listed, and every checksum matching.
# files.tar (only with --all-data) is skipped: it can hold hundreds of GB and
# is not needed to restore Home io itself.
verify_backup() {
  local dir=$1 manifest=$1/MANIFEST
  [[ -f $manifest ]] || fail "$dir has no MANIFEST: the backup is missing or did not finish"
  [[ $(head -n1 "$manifest") == "$BACKUP_HEADER" ]] ||
    fail "$dir is not a Home io backup made by backup-homeio.sh"
  local name
  for name in "${BACKUP_REQUIRED[@]}"; do
    grep -qxE "[0-9a-f]{64}  ${name//./\\.}" "$manifest" || fail "the backup manifest does not list $name"
  done
  say "verifying backup checksums in $dir (this reads the whole backup)"
  tail -n +3 "$manifest" | grep -v '  \./files\.tar$' |
    (cd "$dir" && sha256sum --check --quiet --strict) ||
    fail "the backup in $dir is damaged (checksums differ); take a new one"
}

check_homeio() {
  if homeio_present; then
    [[ $NO_HOMEIO -eq 0 ]] || fail "Home io is installed here; --no-homeio is not allowed"
    [[ -n $BACKUP_DIR ]] ||
      fail "Home io is installed here: back it up first (sudo ./backup-homeio.sh <dest>) and pass --backup-dir <dest>/homeio-backup-<time>"
    verify_backup "$(realpath "$BACKUP_DIR")"
    say "Home io backup verified"
  elif [[ -n $BACKUP_DIR ]]; then
    verify_backup "$(realpath "$BACKUP_DIR")"
  else
    [[ $NO_HOMEIO -eq 1 ]] ||
      fail "Home io was not detected; pass --no-homeio to confirm there is nothing to back up"
  fi
}

# --- ports ------------------------------------------------------------------

port_in_use() {
  if command -v ss >/dev/null; then
    ss -Htln "sport = :$1" | grep -q .
  else
    (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null
  fi
}

# The port LarOS will listen on: the one already in lar.env on an upgrade, or the
# first free one from 3100 up on a first install.
choose_port() {
  if [[ -f $CONF_DIR/lar.env ]]; then
    sed -nE 's/^LAR_ADDR=.*:([0-9]+)[[:space:]]*$/\1/p' "$CONF_DIR/lar.env" | tail -n1
    return
  fi
  local port
  for port in $(seq "$DEFAULT_PORT" $((DEFAULT_PORT + 99))); do
    port_in_use "$port" || { echo "$port"; return; }
  done
  fail "no free port between $DEFAULT_PORT and $((DEFAULT_PORT + 99))"
}

# --- install ----------------------------------------------------------------

install_program() {
  say "installing the program to $PREFIX"
  run install -d -m 755 "$PREFIX/bin"
  # Copied next to the old one and renamed over it: never a half-written binary.
  run install -m 755 "$SRC/bin/lar" "$PREFIX/bin/lar.new"
  run mv -f "$PREFIX/bin/lar.new" "$PREFIX/bin/lar"
  run rm -rf "$PREFIX/web.new" "$PREFIX/web.old"
  run cp -R "$SRC/web" "$PREFIX/web.new"
  [[ -d $PREFIX/web ]] && run mv "$PREFIX/web" "$PREFIX/web.old"
  run mv "$PREFIX/web.new" "$PREFIX/web"
  run rm -rf "$PREFIX/web.old"
  local extra
  for extra in uninstall.sh backup-homeio.sh lar.env.example INSTALL.md VERSION; do
    [[ -f $SRC/$extra ]] && run install -m 644 "$SRC/$extra" "$PREFIX/$extra"
  done
  run chmod 755 "$PREFIX/uninstall.sh" "$PREFIX/backup-homeio.sh"
}

install_config() {
  local port=$1
  run install -d -m 700 "$CONF_DIR"
  if [[ -f $CONF_DIR/lar.env ]]; then
    say "keeping existing $CONF_DIR/lar.env"
    return
  fi
  say "writing $CONF_DIR/lar.env (trial mode, port $port)"
  if [[ $DRY_RUN -eq 1 ]]; then
    printf '[dry-run] sed s/3100/%s/ lar.env.example > %s/lar.env\n' "$port" "$CONF_DIR"
  else
    sed -E "s/^LAR_ADDR=.*/LAR_ADDR=0.0.0.0:$port/" "$SRC/lar.env.example" >"$CONF_DIR/lar.env"
    chmod 600 "$CONF_DIR/lar.env"
  fi
}

install_data_dirs() {
  say "preparing $DATA_DIR"
  run install -d -m 700 "$DATA_DIR" "$DATA_DIR/files" "$DATA_DIR/samba"
}

start_service() {
  say "installing and starting lar.service"
  run install -m 644 "$SRC/lar.service" "$UNIT"
  run systemctl daemon-reload
  run systemctl enable lar
  run systemctl restart lar
}

wait_healthy() {
  local url="http://127.0.0.1:$1/api/health"
  [[ $DRY_RUN -eq 1 ]] && { printf '[dry-run] wait for %s\n' "$url"; return; }
  for _ in $(seq 30); do
    if curl -fsS -o /dev/null "$url" 2>/dev/null; then return; fi
    sleep 1
  done
  systemctl status lar --no-pager >&2 || true
  fail "LarOS did not answer $url within 30 s; see: journalctl -u lar -n 50"
}

main() {
  check_root
  check_platform
  check_homeio
  local port
  port=$(choose_port)
  [[ -n $port ]] || fail "could not read the port from $CONF_DIR/lar.env (LAR_ADDR)"
  install_program
  install_config "$port"
  install_data_dirs
  start_service
  wait_healthy "$port"
  local ip
  ip=$(hostname -I 2>/dev/null | awk '{print $1}')
  echo
  [[ $DRY_RUN -eq 1 ]] && { echo "dry run finished: nothing was changed"; return; }
  echo "LarOS is running: http://${ip:-<this machine>}:$port"
  echo "Settings: $CONF_DIR/lar.env   Logs: journalctl -u lar -f"
  echo "Remove: sudo $PREFIX/uninstall.sh [--purge]"
}

main
