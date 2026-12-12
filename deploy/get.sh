#!/usr/bin/env bash
# One-line LarOS installer: downloads the right release from GitHub, checks it
# and runs its install.sh.
#
#   curl -fsSL https://raw.githubusercontent.com/lucasromanomr/lar.os/main/deploy/get.sh | sudo bash
#   curl -fsSL .../get.sh | sudo bash -s -- --beta             # newest beta or stable, whichever is newer
#   curl -fsSL .../get.sh | sudo bash -s -- --version 0.2.0     # one exact version
#   curl -fsSL .../get.sh | sudo bash -s -- --dry-run           # show what would happen
#   curl -fsSL .../get.sh | bash -s -- --check --beta           # inspect this machine without installing
#
# Any other option (for example --backup-dir <dir> next to the previous installation) is passed to
# install.sh. docs/install.md is the full guide.
set -euo pipefail
umask 022

REPO=${LAR_REPO:-lucasromanomr/lar.os}
API=https://api.github.com/repos/$REPO
CHANNEL=stable VERSION="" PASS=() DRY_RUN=0 CHECK=0 JSON=0

say() { printf '== %s\n' "$*"; }
fail() { echo "error: $*" >&2; exit 1; }
usage() {
  cat <<'EOF'
Usage: bash get.sh [--check [--json]] [--beta | --version VERSION]
       sudo bash get.sh [--beta | --version VERSION] [--dry-run] [installer options]

--check inspects the current machine and available release assets without sudo.
--json prints the check report as JSON.
--beta opts in to pre-releases. The default channel is stable.
EOF
}

while [[ $# -gt 0 ]]; do
  case $1 in
    --beta) CHANNEL=beta ;;
    --version)
      [[ $# -ge 2 ]] || fail "--version needs a value"
      VERSION=${2#v}
      [[ $VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.+-]+)?$ ]] || fail "invalid release version: $2"
      shift
      ;;
    --dry-run) DRY_RUN=1; PASS+=("$1") ;;
    --check) CHECK=1 ;;
    --json) JSON=1 ;;
    -h | --help) usage; exit 0 ;;
    *) PASS+=("$1") ;;
  esac
  shift
done

release_arch() {
  case $1 in
    aarch64 | arm64) echo aarch64 ;;
    x86_64 | amd64) echo x86_64 ;;
    *) return 1 ;;
  esac
}

gh_get() { curl -fsSL --max-time 20 -H 'Accept: application/vnd.github+json' -H 'User-Agent: LarOS-installer' "$@"; }

# Tag of the release to install: an exact version, or the newest one of the channel.
# The releases list is newest first; stable skips pre-releases and drafts.
pick_tag() {
  if [[ -n $VERSION ]]; then echo "v$VERSION"; return; fi
  local json fields
  json=$(gh_get "$API/releases?per_page=30") || return 1
  # The three fields in API order (tag_name, draft, prerelease) for each release;
  # no jq on a stock system. Release notes cannot match: their quotes are escaped.
  fields=$(grep -oE '"(tag_name|draft|prerelease)": *("[^"]*"|true|false)' <<< "$json" || true)
  sed -E 's/^"([a-z_]+)": *"?([^"]*)"?$/\1 \2/' <<< "$fields" |
    awk -v channel="$CHANNEL" '
      $1 == "tag_name" { tag = $2 }
      $1 == "draft" { draft = $2 }
      $1 == "prerelease" && !selected {
        if (draft == "false" && (channel == "beta" || $2 == "false")) { print tag; selected = 1 }
      }'
}

release_missing() {
  printf 'No %s release of LarOS found in %s.' "$CHANNEL" "$REPO"
  if [[ $CHANNEL == stable ]]; then printf ' To opt in to a pre-release, rerun with --beta.'; fi
}

json_string() {
  local value=${1//[[:cntrl:]]/}
  value=${value//\\/\\\\}
  value=${value//\"/\\\"}
  printf '"%s"' "$value"
}

report() {
  local key=$1 status=$2 detail=$3
  if [[ $status == fail ]]; then READY=false; fi
  if [[ $JSON -eq 1 ]]; then
    REPORT+=("{\"key\":\"$key\",\"status\":\"$status\",\"detail\":$(json_string "$detail")}")
  else
    printf '%-5s %-16s %s\n' "$status" "$key" "$detail"
  fi
}

check_platform() {
  local os distro machine bitness libc init
  os=$(uname -s)
  distro=$(sed -n 's/^PRETTY_NAME=//p' /etc/os-release 2>/dev/null || true)
  distro=${distro#\"}
  distro=${distro%\"}
  machine=$(uname -m)
  ARCH=$(release_arch "$machine" || true)
  bitness=$(getconf LONG_BIT 2>/dev/null || true)
  libc=$(getconf GNU_LIBC_VERSION 2>/dev/null || true)
  init=$(ps -p 1 -o comm= 2>/dev/null || true)
  if [[ $os == Linux ]]; then report os pass "${distro:-Linux}"; else report os fail "$os (64-bit Linux is required)"; fi
  if [[ -n $ARCH && $bitness == 64 ]]; then
    report architecture pass "$machine, 64-bit userspace"
  else
    report architecture fail "$machine, ${bitness:-unknown}-bit userspace (64-bit arm64 or x86_64 is required)"
  fi
  if command -v systemctl >/dev/null && [[ $init =~ ^[[:space:]]*systemd[[:space:]]*$ ]]; then
    report systemd pass "systemd is PID 1"
  else
    report systemd fail "systemctl must be installed and systemd must be PID 1 on the target machine"
  fi
  if [[ $libc =~ ^glibc\ ([0-9]+)\.([0-9]+) ]] &&
    (( BASH_REMATCH[1] > 2 || (BASH_REMATCH[1] == 2 && BASH_REMATCH[2] >= 31) )); then
    report glibc pass "$libc"
  else
    report glibc fail "${libc:-not detected} (glibc 2.31 or later is required)"
  fi
}

check_space() {
  local key=$1 target=$2 path=$2 free
  while [[ ! -d $path ]]; do
    path=${path%/*}
    path=${path:-/}
  done
  free=$(LC_ALL=C df -Pk -- "$path" 2>/dev/null | awk 'NR == 2 { print $4 }' || true)
  if [[ ! $free =~ ^[0-9]+$ ]]; then
    report "$key" fail "could not read free space for $target"
  elif (( free >= 1953125 )); then
    report "$key" pass "$((free / 1024)) MiB free for $target"
  else
    report "$key" fail "$((free / 1024)) MiB free for $target (2 GB is required)"
  fi
}

check_resources() {
  local ram
  ram=$(awk '$1 == "MemTotal:" { print $2; exit }' /proc/meminfo 2>/dev/null || true)
  if [[ ! $ram =~ ^[0-9]+$ ]]; then
    report memory fail "could not read total memory"
  elif (( ram >= 976563 )); then
    report memory pass "$((ram / 1024)) MiB reported by Linux"
  elif (( ram >= 921600 )); then
    report memory warn "$((ram / 1024)) MiB available to Linux. Confirm the machine has 1 GB of RAM before installing."
  else
    report memory fail "$((ram / 1024)) MiB available to Linux (1 GB of RAM is required)"
  fi
  check_space install_storage /opt/lar
  check_space state_storage /var/lib/lar
}

check_programs() {
  local tool docker_version
  for tool in curl tar; do
    if command -v "$tool" >/dev/null; then report "$tool" pass "available"; else report "$tool" fail "not installed"; fi
  done
  if command -v sha256sum >/dev/null || command -v shasum >/dev/null; then
    report checksum pass "SHA-256 verification available"
  else
    report checksum fail "install sha256sum or shasum"
  fi
  docker_version=$(docker --version 2>/dev/null || true)
  if [[ $docker_version =~ ^Docker\ version\ ([0-9]+)\. ]] && (( BASH_REMATCH[1] >= 24 )) &&
    docker compose version >/dev/null 2>&1; then
    report docker pass "$docker_version, Compose available (daemon not checked)"
  else
    report docker warn "Apps and the Store need Docker 24 or later with Compose"
  fi
}

check_release() {
  local tag url name
  if ! command -v curl >/dev/null || [[ -z $ARCH ]]; then
    report release fail "curl and a supported CPU are needed to check package availability"
  elif ! tag=$(pick_tag 2>/dev/null); then
    report release fail "could not reach GitHub releases for $REPO over HTTPS"
  elif [[ -z $tag ]]; then
    report release fail "$(release_missing)"
  else
    url="https://github.com/$REPO/releases/download/$tag"
    name="lar-${tag#v}-$ARCH.tar.gz"
    if curl -fsIL --max-time 15 -o /dev/null "$url/$name" 2>/dev/null &&
      curl -fsIL --max-time 15 -o /dev/null "$url/$name.sha256" 2>/dev/null; then
      report release pass "$tag has a published $ARCH package and SHA-256 checksum"
    else
      report release fail "could not verify the $ARCH package and SHA-256 checksum for $tag"
    fi
  fi
}

check_machine() {
  READY=true REPORT=() ARCH=""
  check_platform
  check_resources
  check_programs
  check_release
  if [[ $JSON -eq 1 ]]; then
    printf '{"ready":%s,"checks":[%s]}\n' "$READY" "$(IFS=,; echo "${REPORT[*]}")"
  elif [[ $READY == true ]]; then
    say "checks passed. No installation was performed."
  else
    say "resolve the failures before installing. No installation was performed."
  fi
  [[ $READY == true ]]
}

if [[ $CHECK -eq 1 ]]; then
  [[ ${#PASS[@]} -eq 0 ]] || fail "--check accepts only --json, --beta and --version"
  check_machine
  exit
fi
[[ $JSON -eq 0 ]] || fail "--json requires --check"
[[ $(uname -s) == Linux ]] || fail "LarOS runs on Linux only"
MACHINE=$(uname -m)
ARCH=$(release_arch "$MACHINE") || fail "unsupported CPU $MACHINE: LarOS needs a 64-bit arm64 or x86_64 system"
[[ $EUID -eq 0 || $DRY_RUN -eq 1 ]] || fail "run as root: curl ... | sudo bash"
command -v curl >/dev/null || fail "curl is required (apt install curl)"
command -v systemctl >/dev/null || fail "systemd is required"
if command -v sha256sum >/dev/null; then SHA256=(sha256sum); else SHA256=(shasum -a 256); fi

TAG=$(pick_tag) || fail "could not reach GitHub releases for $REPO"
[[ -n $TAG ]] || fail "$(release_missing)"
V=${TAG#v}
NAME="lar-$V-$ARCH"
URL="https://github.com/$REPO/releases/download/$TAG"
say "installing LarOS $V ($ARCH) from $REPO"

WORK=$(mktemp -d /tmp/lar-get.XXXXXX)
trap 'rm -rf "$WORK"' EXIT
curl -fL --progress-bar -o "$WORK/$NAME.tar.gz" "$URL/$NAME.tar.gz" || fail "download failed: $URL/$NAME.tar.gz"
curl -fsSL -o "$WORK/$NAME.tar.gz.sha256" "$URL/$NAME.tar.gz.sha256" || fail "checksum file missing for $NAME"
(cd "$WORK" && "${SHA256[@]}" -c "$NAME.tar.gz.sha256" >/dev/null) || fail "checksum mismatch: the download is damaged"
say "checksum verified"
tar -xzf "$WORK/$NAME.tar.gz" -C "$WORK" --no-same-owner
[[ -x $WORK/$NAME/install.sh ]] || fail "$NAME.tar.gz has no install.sh"

if ! command -v docker >/dev/null; then
  echo "note: Docker is not installed; apps and the Store need it (see docs/install.md)." >&2
fi

ARGS=("${PASS[@]}")
# A machine that already runs LarOS is upgraded in place.
if [[ -x /opt/lar/bin/lar && -f /etc/lar/lar.env ]]; then
  ARGS=(--upgrade "${PASS[@]}")
elif [[ " ${PASS[*]} " != *" --backup-dir "* && ! -e /opt/home-server ]]; then
  # An older published package may only accept the previous standalone flag.
  if grep -q -- '--standalone' "$WORK/$NAME/install.sh"; then
    ARGS=(--standalone "${PASS[@]}")
  else
    ARGS=(--no-homeio "${PASS[@]}")
  fi
fi
"$WORK/$NAME/install.sh" "${ARGS[@]}"
