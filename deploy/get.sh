#!/usr/bin/env bash
# One-line LarOS installer: downloads the right release from GitHub, checks it
# and runs its install.sh.
#
#   curl -fsSL https://raw.githubusercontent.com/lucasromanomr/lar.os/main/deploy/get.sh | sudo bash
#   curl -fsSL .../get.sh | sudo bash -s -- --beta             # newest beta or stable, whichever is newer
#   curl -fsSL .../get.sh | sudo bash -s -- --version 0.2.0     # one exact version
#   curl -fsSL .../get.sh | sudo bash -s -- --dry-run           # show what would happen
#
# Any other option (for example --backup-dir <dir> next to Home io) is passed to
# install.sh. docs/install.md is the full guide.
set -euo pipefail
umask 022

REPO=${LAR_REPO:-lucasromanomr/lar.os}
API=https://api.github.com/repos/$REPO
CHANNEL=stable VERSION="" PASS=() DRY_RUN=0

say() { printf '== %s\n' "$*"; }
fail() { echo "error: $*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
  case $1 in
    --beta) CHANNEL=beta ;;
    --version) [[ $# -ge 2 ]] || fail "--version needs a value"; VERSION=${2#v}; shift ;;
    --dry-run) DRY_RUN=1; PASS+=("$1") ;;
    -h | --help) sed -n '2,12p' "$0" 2>/dev/null || true; exit 0 ;;
    *) PASS+=("$1") ;;
  esac
  shift
done

[[ $(uname -s) == Linux ]] || fail "LarOS runs on Linux only"
case $(uname -m) in
  aarch64 | arm64) ARCH=aarch64 ;;
  x86_64 | amd64) ARCH=x86_64 ;;
  *) fail "unsupported CPU $(uname -m): LarOS needs a 64-bit arm64 or x86_64 system" ;;
esac
[[ $EUID -eq 0 || $DRY_RUN -eq 1 ]] || fail "run as root: curl ... | sudo bash"
command -v curl >/dev/null || fail "curl is required (apt install curl)"
command -v systemctl >/dev/null || fail "systemd is required"
if command -v sha256sum >/dev/null; then SHA256=(sha256sum); else SHA256=(shasum -a 256); fi

gh_get() { curl -fsSL -H 'Accept: application/vnd.github+json' -H 'User-Agent: LarOS-installer' "$@"; }

# Tag of the release to install: an exact version, or the newest one of the channel.
# The releases list is newest first; stable skips pre-releases and drafts.
pick_tag() {
  if [[ -n $VERSION ]]; then echo "v$VERSION"; return; fi
  local json
  json=$(gh_get "$API/releases?per_page=30") || fail "could not reach GitHub releases for $REPO"
  # The three fields in API order (tag_name, draft, prerelease) for each release;
  # no jq on a stock system. Release notes cannot match: their quotes are escaped.
  printf '%s' "$json" |
    grep -oE '"(tag_name|draft|prerelease)": *("[^"]*"|true|false)' |
    sed -E 's/^"([a-z_]+)": *"?([^"]*)"?$/\1 \2/' |
    awk -v channel="$CHANNEL" '
      $1 == "tag_name" { tag = $2 }
      $1 == "draft" { draft = $2 }
      $1 == "prerelease" {
        if (draft == "false" && (channel == "beta" || $2 == "false")) { print tag; exit }
      }'
}

TAG=$(pick_tag)
[[ -n $TAG ]] || fail "no $CHANNEL release of LarOS found in $REPO"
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
  ARGS=(--no-homeio "${PASS[@]}")
fi
"$WORK/$NAME/install.sh" "${ARGS[@]}"
