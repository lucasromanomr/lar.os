#!/usr/bin/env bash
# Installs (or upgrades) LarOS from an unpacked release folder.
#
#   sudo ./install.sh --standalone          # new server
#   sudo ./install.sh --standalone --skip-docker   # leave container setup to the owner
#   sudo ./install.sh --backup-dir <dir>   # migration requires a verified backup,
#                                          # and LarOS starts in trial mode next to it
#   sudo ./install.sh --upgrade            # replace an installed LarOS, roll back if it
#                                          # does not come up (used by the in-app updater)
#   ./install.sh --dry-run ...             # print every action, change nothing
#
# docs/install.md is the user guide; docs/features/install.md has the details.
#
# Layout it creates (docs/features/install.md):
#   /opt/lar/bin/lar, /opt/lar/web/   program and web UI (replaced on upgrade)
#   /etc/lar/lar.env                  settings (created once, never overwritten)
#   /var/lib/lar/                     database, files root, Samba include (kept)
#   /etc/systemd/system/lar.service   the service
#
# Safe to run again: an upgrade swaps the program and web UI and restarts LarOS;
# settings and data stay as they are. --upgrade keeps the previous program as
# /opt/lar/bin/lar.previous and /opt/lar/web.previous and puts them back when
# the new version does not answer /api/health within 60 s.
set -euo pipefail
umask 022

SRC=$(cd "$(dirname "$0")" && pwd)
PREFIX=/opt/lar
CONF_DIR=/etc/lar
DATA_DIR=/var/lib/lar
UNIT=/etc/systemd/system/lar.service
# Where the existing installation lives (overridable for tests).
LEGACY_DIR=${LEGACY_DIR:-${HOMEIO_DIR:-/opt/home-server}}
DEFAULT_PORT=3100
# Files root of the normal setup (trial mode keeps files under /var/lib/lar).
FILES_ROOT=${FILES_ROOT:-/DATA}
TRIAL=0
BACKUP_HEADER="lar-backup legacy 1"
PREVIOUS_HEADER="lar-backup homeio 1"
# Required files in a migration backup (same list as `lar migrate`).
BACKUP_REQUIRED=(./database.dump ./config.tar.gz ./system/volumes.txt)

usage() { echo "usage: sudo $0 (--standalone | --backup-dir <dir> | --upgrade) [--dry-run] [--skip-docker]" >&2; exit 2; }
say() { printf '== %s\n' "$*"; }
fail() { echo "error: $*" >&2; exit 1; }

BACKUP_DIR="" STANDALONE=0 DRY_RUN=0 UPGRADE=0 SKIP_DOCKER=0
while [[ $# -gt 0 ]]; do
  case $1 in
    --backup-dir) [[ $# -ge 2 ]] || usage; BACKUP_DIR=$2; shift ;;
    --standalone|--no-homeio) STANDALONE=1 ;;
    --dry-run) DRY_RUN=1 ;;
    --skip-docker) SKIP_DOCKER=1 ;;
    --upgrade) UPGRADE=1 ;;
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

# Check local evidence first. A stopped container still owns its data.
legacy_present() {
  [[ -e $LEGACY_DIR || -d /var/lib/home-server/stacks ]] && return 0
  systemctl is-active --quiet home-server 2>/dev/null && return 0
  systemctl cat home-server.service >/dev/null 2>&1 && return 0
  command -v docker >/dev/null || return 1
  local names
  if { systemctl is-active --quiet docker.socket 2>/dev/null && ! systemctl is-active --quiet docker.service 2>/dev/null; } ||
    ! names=$(env -u DOCKER_CONTEXT -u DOCKER_HOST -u DOCKER_TLS -u DOCKER_TLS_VERIFY -u DOCKER_API_VERSION \
      timeout -k 2 5 docker --host unix:///var/run/docker.sock ps -a --format '{{.Names}}' </dev/null 2>/dev/null); then
    echo "warning: could not check local Docker containers for a previous installation" >&2
    # An explicit migration should stay isolated if we cannot inspect containers.
    [[ -n $BACKUP_DIR ]]
  else
    grep -qi homeio <<< "$names"
  fi
}

# A backup written by backup-legacy.sh: MANIFEST present (written last), the
# right header, the required files listed, and every checksum matching.
# files.tar (only with --all-data) is skipped: it can hold hundreds of GB and
# is not needed to restore the previous installation itself.
verify_backup() {
  local dir=$1 manifest=$1/MANIFEST
  [[ -f $manifest ]] || fail "$dir has no MANIFEST: the backup is missing or did not finish"
  local header
  header=$(head -n1 "$manifest")
  [[ $header == "$BACKUP_HEADER" || $header == "$PREVIOUS_HEADER" ]] ||
    fail "$dir is not a migration backup made by backup-legacy.sh"
  local name
  for name in "${BACKUP_REQUIRED[@]}"; do
    grep -qxE "[0-9a-f]{64}  ${name//./\\.}" "$manifest" || fail "the backup manifest does not list $name"
  done
  say "verifying backup checksums in $dir (this reads the whole backup)"
  tail -n +3 "$manifest" | grep -v '  \./files\.tar$' |
    (cd "$dir" && sha256sum --check --quiet --strict) ||
    fail "the backup in $dir is damaged (checksums differ); take a new one"
}

check_legacy() {
  if legacy_present; then
    [[ $STANDALONE -eq 0 ]] || fail "An existing installation was detected; --standalone is not allowed"
    [[ -n $BACKUP_DIR ]] ||
      fail "An existing installation was detected: back it up first (sudo ./backup-legacy.sh <dest>) and pass --backup-dir <dest>/legacy-backup-<time>"
    verify_backup "$(realpath "$BACKUP_DIR")"
    TRIAL=1
    say "Migration backup verified"
  elif [[ -n $BACKUP_DIR ]]; then
    verify_backup "$(realpath "$BACKUP_DIR")"
  else
    [[ $STANDALONE -eq 1 ]] ||
      fail "No existing installation was detected; pass --standalone to confirm there is nothing to back up"
  fi
}

# Decide before creating any LarOS files. The helper checks container software
# and host compatibility separately. A failed optional setup must not stop LarOS.
prepare_apps() {
  [[ $STANDALONE -eq 1 && $TRIAL -eq 0 && -z $BACKUP_DIR && $SKIP_DOCKER -eq 0 ]] || return 0
  local path
  for path in "$PREFIX" "$CONF_DIR" "$DATA_DIR" "$UNIT"; do
    [[ ! -e $path && ! -L $path ]] || return 0
  done
  systemctl cat lar.service >/dev/null 2>&1 && return 0
  local args=()
  if [[ $DRY_RUN -eq 1 ]]; then args+=(--dry-run); fi
  bash "$SRC/prepare-docker.sh" "${args[@]}" ||
    echo "warning: Docker setup did not finish. Continuing with LarOS. Apps may be unavailable." >&2
}

# --- ports ------------------------------------------------------------------

port_in_use() {
  if command -v ss >/dev/null; then
    ss -Htln "sport = :$1" | grep . >/dev/null
  else
    (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null
  fi
}

# The port LarOS will listen on: the one already in lar.env on an upgrade; on a
# first install 80 for the normal setup when it is free, otherwise (and always
# next to the previous installation, which holds 80, 443 and 3000) the first free one from 3100 up.
choose_port() {
  if [[ -f $CONF_DIR/lar.env ]]; then
    sed -nE 's/^LAR_ADDR=.*:([0-9]+)[[:space:]]*$/\1/p' "$CONF_DIR/lar.env" | tail -n1
    return
  fi
  if [[ $TRIAL -eq 0 ]] && ! port_in_use 80; then echo 80; return; fi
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
  for extra in uninstall.sh backup-legacy.sh lar.env.example INSTALL.md LICENSE.md LICENSING.md VERSION; do
    [[ -f $SRC/$extra ]] && run install -m 644 "$SRC/$extra" "$PREFIX/$extra"
  done
  run chmod 755 "$PREFIX/uninstall.sh" "$PREFIX/backup-legacy.sh"
}

# lar.env.example holds the trial setup; the normal setup changes
# the lines the example marks "Real setup" (docs/install.md lists them).
install_config() {
  local port=$1
  run install -d -m 700 "$CONF_DIR"
  if [[ -f $CONF_DIR/lar.env ]]; then
    say "keeping existing $CONF_DIR/lar.env"
    return
  fi
  local edits=(-e "s/^LAR_ADDR=.*/LAR_ADDR=0.0.0.0:$port/")
  if [[ $TRIAL -eq 0 ]]; then
    local https=""
    port_in_use 443 || https=0.0.0.0:443
    edits+=(-e "s|^LAR_HTTPS_ADDR=.*|LAR_HTTPS_ADDR=$https|"
      -e "s|^LAR_FILES_ROOT=.*|LAR_FILES_ROOT=$FILES_ROOT|"
      -e "s|^LAR_SAMBA_CONF=.*|LAR_SAMBA_CONF=/etc/samba/lar.conf|"
      -e "s|^LAR_TRIAL=.*|LAR_TRIAL=0|")
    say "writing $CONF_DIR/lar.env (port $port, files in $FILES_ROOT)"
  else
    say "writing $CONF_DIR/lar.env (trial mode, port $port)"
  fi
  if [[ $DRY_RUN -eq 1 ]]; then
    printf '[dry-run] sed %s lar.env.example > %s/lar.env\n' "${edits[*]}" "$CONF_DIR"
  else
    sed -E "${edits[@]}" "$SRC/lar.env.example" >"$CONF_DIR/lar.env"
    chmod 600 "$CONF_DIR/lar.env"
  fi
}

install_data_dirs() {
  say "preparing $DATA_DIR"
  run install -d -m 700 "$DATA_DIR" "$DATA_DIR/files" "$DATA_DIR/samba"
  # The Files root of the normal setup; kept (never purged) like any data disk.
  [[ $TRIAL -eq 1 || -d $FILES_ROOT ]] || run install -d -m 755 "$FILES_ROOT"
}

start_service() {
  say "installing and starting lar.service"
  run install -m 644 "$SRC/lar.service" "$UNIT"
  run systemctl daemon-reload
  run systemctl enable lar
  run systemctl restart lar
}

# True once LarOS answers /api/health on the port, within $2 seconds.
healthy_within() {
  local url="http://127.0.0.1:$1/api/health" start=$SECONDS
  health_waited=0
  [[ $DRY_RUN -eq 1 ]] && { printf '[dry-run] wait for %s\n' "$url"; return 0; }
  while (( SECONDS - start < $2 )); do
    if curl --max-time 1 -fsS -o /dev/null "$url" 2>/dev/null; then
      health_waited=$((SECONDS - start))
      return 0
    fi
    health_waited=$((SECONDS - start))
    if [[ -n $progress_dir ]]; then
      upgrade_note info "Waiting for /api/health (${health_waited} s elapsed)"
    fi
    if (( health_waited < $2 )); then sleep 1; fi
  done
  health_waited=$((SECONDS - start))
  return 1
}

wait_healthy() {
  healthy_within "$1" 30 && return
  systemctl status lar --no-pager >&2 || true
  fail "LarOS did not answer http://127.0.0.1:$1/api/health within 30 s; see: journalctl -u lar -n 50"
}

# --- upgrade ----------------------------------------------------------------

progress_dir="" upgrade_started="" upgrade_step=launch rollback_from=null
from_json=null to_json=null
swap_started=0 health_waited=0

timestamp() { date -u +'%Y-%m-%dT%H:%M:%SZ'; }

# Version files may be absent on a manual install. Only version characters go
# into the JSON so even an unexpected version file cannot break its syntax.
version_json() {
  local version=$1
  if [[ $version =~ ^v?[0-9]+[.][0-9]+[.][0-9]+[a-zA-Z0-9.+-]*$ ]]; then
    printf '"%s"' "$version"
  else
    printf 'null'
  fi
}

read_version() {
  if [[ -f $1 ]]; then awk 'NR == 1 { print $1; exit }' "$1"; fi
}

start_progress() {
  [[ $DRY_RUN -eq 0 ]] || return 0
  local dir=${LAR_UPDATE_PROGRESS_DIR:-$DATA_DIR/updates}
  (umask 077; mkdir -p "$dir")
  dir=$(cd "$dir" && pwd -P)
  case $dir in "$PREFIX" | "$PREFIX"/*) fail "update progress must live outside $PREFIX" ;; esac
  progress_dir=$dir
  upgrade_started=${LAR_UPDATE_STARTED_AT:-$(timestamp)}
  [[ $upgrade_started =~ ^[0-9T:Z.-]+$ ]] || fail "invalid update start time"
  from_json=$(version_json "${LAR_UPDATE_FROM:-$(read_version "$PREFIX/VERSION")}")
  to_json=$(version_json "${LAR_UPDATE_TO:-$(read_version "$SRC/VERSION")}")
}

upgrade_note() {
  local level=$1 message=$2 at
  say "$message"
  [[ -n $progress_dir ]] || return 0
  at=$(timestamp)
  if ! printf '%s\t%s\t%s\t%s\n' "$upgrade_started" "$at" "$level" "$message" >>"$progress_dir/progress.log"; then
    echo "warning: could not append the update log" >&2
  fi
}

write_progress() {
  local outcome=$1 now tmp finished=null
  [[ -n $progress_dir ]] || return 0
  now=$(timestamp) || return 1
  if [[ $outcome != running ]]; then finished=\"$now\"; fi
  tmp=$(mktemp "$progress_dir/progress.json.XXXXXX") || return 1
  if printf '{"startedAt":"%s","updatedAt":"%s","from":%s,"to":%s,"step":"%s","downloadPercent":100,"rollbackFrom":%s,"outcome":"%s","finishedAt":%s}\n' \
    "$upgrade_started" "$now" "$from_json" "$to_json" "$upgrade_step" "$rollback_from" "$outcome" "$finished" >"$tmp" &&
    mv -f "$tmp" "$progress_dir/progress.json"; then
    return 0
  fi
  rm -f "$tmp"
  return 1
}

upgrade_phase() {
  upgrade_step=$1
  upgrade_note info "$2"
  write_progress running || echo "warning: could not record the update step" >&2
}

# Keeps all files needed to start the running release again after a failed swap.
keep_previous() {
  upgrade_note info "Saving the current release for rollback"
  run cp -f "$PREFIX/bin/lar" "$PREFIX/bin/lar.previous"
  run rm -rf "$PREFIX/web.previous"
  run cp -R "$PREFIX/web" "$PREFIX/web.previous"
  run rm -f "$PREFIX/VERSION.previous" "$PREFIX/lar.service.previous"
  if [[ -f $PREFIX/VERSION ]]; then run cp -f "$PREFIX/VERSION" "$PREFIX/VERSION.previous"; fi
  if [[ -f $UNIT ]]; then run cp -f "$UNIT" "$PREFIX/lar.service.previous"; fi
}

restore_optional() {
  if [[ -f $1 ]]; then run mv -f "$1" "$2"; else run rm -f "$2"; fi
}

roll_back() {
  local port=$1
  rollback_from=\"$upgrade_step\"
  upgrade_phase rollback "Rolling back to the previous release"
  run systemctl stop lar || true
  run mv -f "$PREFIX/bin/lar.previous" "$PREFIX/bin/lar" &&
    run rm -rf "$PREFIX/web" &&
    run mv "$PREFIX/web.previous" "$PREFIX/web" &&
    restore_optional "$PREFIX/VERSION.previous" "$PREFIX/VERSION" &&
    restore_optional "$PREFIX/lar.service.previous" "$UNIT" &&
    run systemctl daemon-reload || return 1
  # Repeated failures in the new release may have hit the unit's start limit.
  run systemctl reset-failed lar || true
  run systemctl restart lar &&
    healthy_within "$port" 60
}

upgrade_failed() {
  local status=$1 port=$2
  if [[ $status -eq 0 ]]; then return; fi
  if [[ $swap_started -eq 1 ]]; then
    upgrade_note error "The new release failed during $upgrade_step"
    if roll_back "$port"; then
      upgrade_note info "Previous release is healthy after ${health_waited} s"
      write_progress rolled_back || echo "warning: could not record rollback completion" >&2
      return
    fi
  fi
  upgrade_note error "Upgrade failed during $upgrade_step; see journalctl -u lar-update"
  write_progress failed || echo "warning: could not record the update failure" >&2
}

# An EXIT trap records early failures and restores the old release when a
# command fails after stopping the service, including a failed service start.
upgrade() {
  start_progress
  local port recovery_port=0
  trap 'upgrade_failed "$?" 0' EXIT
  port=$(choose_port)
  if [[ $port =~ ^[0-9]+$ ]]; then recovery_port=$port; fi
  # Expand port here because a successful return ends the function's local scope.
  trap 'upgrade_failed "$?" '"$recovery_port" EXIT
  [[ -x $PREFIX/bin/lar && -d $PREFIX/web && -f $CONF_DIR/lar.env ]] ||
    fail "--upgrade needs an installed LarOS ($PREFIX and $CONF_DIR/lar.env); install it first"
  [[ $port =~ ^[0-9]+$ ]] || fail "could not read the port from $CONF_DIR/lar.env (LAR_ADDR)"
  check_platform
  write_progress running
  keep_previous
  upgrade_phase stop "Stopping LarOS"
  swap_started=1
  run systemctl stop lar
  upgrade_phase replace "Replacing the program and web files"
  install_program
  upgrade_phase restart "Starting LarOS"
  start_service
  upgrade_phase health "Checking /api/health (up to 60 s)"
  healthy_within "$port" 60 || fail "LarOS did not answer /api/health after ${health_waited} s"
  upgrade_note info "The new release is healthy after ${health_waited} s"
  write_progress succeeded || echo "warning: could not record the update result" >&2
  trap - EXIT
  echo "LarOS upgraded to $(read_version "$SRC/VERSION")"
}

# The server listens on IPv4. The first hostname address might belong to a container.
access_address() {
  local ssh_ip default_dev
  read -r _ _ ssh_ip _ <<< "${SSH_CONNECTION:-}"
  default_dev=$(ip -4 route show default 2>/dev/null |
    awk '{for (i=1; i<NF; i++) if ($i=="dev") {print $(i+1); exit}}' || true)
  { ip -o -4 address show up scope global 2>/dev/null || true; } |
    awk -v ssh_ip="$ssh_ip" -v preferred="$default_dev" '
      $3 == "inet" && $2 !~ /^(docker|br-|veth|virbr|cni|podman)/ {
        split($4, addr, "/")
        if (addr[1] == ssh_ip) { print addr[1]; found=1; exit }
        if ($2 == preferred && !route) route=addr[1]
        if (!first && $2 !~ /^(tailscale|tun|wg|zt)/) first=addr[1]
      }
      END { if (!found) print route ? route : first }'
}

main() {
  check_root
  if [[ $UPGRADE -eq 1 ]]; then upgrade; return; fi
  check_platform
  check_legacy
  prepare_apps
  local port
  port=$(choose_port)
  [[ -n $port ]] || fail "could not read the port from $CONF_DIR/lar.env (LAR_ADDR)"
  install_program
  install_config "$port"
  install_data_dirs
  start_service
  wait_healthy "$port"
  local address
  address=$(access_address)
  echo
  if [[ -n $address ]]; then
    echo "Open LarOS on the same network: http://$address:$port"
  else
    echo "Open http://127.0.0.1:$port on the server. On another device, replace 127.0.0.1 with the server's LAN IPv4 address."
  fi
  [[ $DRY_RUN -eq 1 ]] && { echo "dry run finished: nothing was changed"; return; }
  echo "Settings: $CONF_DIR/lar.env   Logs: journalctl -u lar -f"
  echo "Remove: sudo $PREFIX/uninstall.sh [--purge]"
}

main
