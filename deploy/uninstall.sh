#!/usr/bin/env bash
# Removes LarOS: stops and deletes the service and /opt/lar.
#
#   sudo /opt/lar/uninstall.sh            # keeps /etc/lar and /var/lib/lar (data, settings)
#   sudo /opt/lar/uninstall.sh --purge    # also deletes settings and data
#   /opt/lar/uninstall.sh --dry-run       # print every action, change nothing
#
# Never touches Home io, Docker apps or anything outside the paths above. With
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

if [[ $PURGE -eq 1 ]]; then
  # Disks and network shares LarOS mounted live under the data folder (Files >
  # Volumes); deleting it with them mounted would delete their contents.
  if awk '{print $2}' /proc/mounts | grep -q '^/var/lib/lar/'; then
    echo "error: something is still mounted under /var/lib/lar; unmount it first:" >&2
    awk '{print $2}' /proc/mounts | grep '^/var/lib/lar/' >&2
    exit 1
  fi
fi

if [[ -f /etc/systemd/system/lar.service ]]; then
  run systemctl disable --now lar || true
  run rm -f /etc/systemd/system/lar.service
  run systemctl daemon-reload
  run systemctl reset-failed lar 2>/dev/null || true
fi
run rm -rf /opt/lar

if [[ $PURGE -eq 1 ]]; then
  run rm -rf /etc/lar /var/lib/lar
  echo "LarOS removed, with its settings and data."
else
  echo "LarOS removed. Settings in /etc/lar and data in /var/lib/lar were kept (--purge deletes them)."
fi
