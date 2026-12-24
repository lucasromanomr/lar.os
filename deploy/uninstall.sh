#!/usr/bin/env bash
# Removes LarOS: stops and deletes the service and /opt/lar.
#
#   sudo /opt/lar/uninstall.sh            # keeps /etc/lar and /var/lib/lar (data, settings)
#   sudo /opt/lar/uninstall.sh --purge    # also deletes settings and data
#   /opt/lar/uninstall.sh --dry-run       # print every action, change nothing
#
# Also removes the Cloudflare connector, LarOS's own container; a LarOS installed again over the
# kept data starts it again.
#
# Never touches the previous installation, Docker apps or anything outside the paths above. With
# the trial settings, the Files root is /var/lib/lar/files, so --purge deletes
# what was uploaded through LarOS; with LAR_FILES_ROOT=/DATA it does not touch /DATA.
set -euo pipefail

PURGE=0 DRY_RUN=0
for arg in "$@"; do
  case $arg in
    --purge) PURGE=1 ;;
    --dry-run) DRY_RUN=1 ;;
    *) echo "usage: sudo $0 [--purge] [--dry-run]" >&2; exit 2 ;;
  esac
done

run() {
  if [[ $DRY_RUN -eq 1 ]]; then printf '[dry-run] %s\n' "$*"; else "$@"; fi
}

[[ $EUID -eq 0 || $DRY_RUN -eq 1 ]] || { echo "error: run as root (sudo)" >&2; exit 1; }

# Stopped first: a mount LarOS starts on its own (a remote share at boot) can
# still finish while it runs. A purge never goes on with LarOS still running.
if [[ -f /etc/systemd/system/lar.service ]]; then
  if [[ $PURGE -eq 1 ]]; then
    run systemctl stop lar || { echo "error: LarOS did not stop; nothing was removed" >&2; exit 1; }
  else
    run systemctl stop lar || true
  fi
fi

if [[ $PURGE -eq 1 ]]; then
  # Disks and network shares LarOS mounted live under the data folder (Files >
  # Volumes); deleting it with them mounted would delete their contents. awk
  # reads the whole table (no early exit, so no SIGPIPE under pipefail) and
  # matches the folder itself as well as everything below it.
  mounted=$(awk '$2 == "/var/lib/lar" || index($2, "/var/lib/lar/") == 1 { print $2 }' /proc/mounts)
  if [[ -n $mounted ]]; then
    echo "error: something is still mounted under /var/lib/lar; unmount it, then run this again:" >&2
    printf '%s\n' "$mounted" >&2
    exit 1
  fi
fi

if [[ -f /etc/systemd/system/lar.service ]]; then
  run systemctl disable lar || true
  run rm -f /etc/systemd/system/lar.service
  run systemctl daemon-reload
  run systemctl reset-failed lar 2>/dev/null || true
fi
run rm -rf /opt/lar

# The connector would go on publishing this machine without LarOS behind it, and the next
# installation would be on the internet before its first account exists.
if command -v docker >/dev/null; then
  connector=$(timeout -k 2 20 docker ps -aq --filter label=lar.component=cloudflare-tunnel </dev/null 2>/dev/null) || connector=lar-cloudflared
  if [[ -n $connector ]]; then
    # shellcheck disable=SC2086 # one id per word
    run timeout -k 2 60 docker rm -f $connector ||
      echo "warning: the Cloudflare connector is still there; run: docker rm -f lar-cloudflared" >&2
  fi
fi

if [[ $PURGE -eq 1 ]]; then
  run rm -rf /etc/lar /var/lib/lar
  echo "LarOS removed, with its settings and data."
else
  echo "LarOS removed. Settings in /etc/lar and data in /var/lib/lar were kept (--purge deletes them)."
fi
