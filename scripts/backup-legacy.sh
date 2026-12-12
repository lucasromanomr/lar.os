#!/usr/bin/env bash
# Full backup of an existing native installation, taken before LarOS touches anything.
#
#   sudo scripts/backup-legacy.sh <destination> [--all-data] [--live]
#
# Writes <destination>/legacy-backup-<UTC time>/ with:
#   database.dump    pg_dump of the previous installation's Postgres (custom format, checked with pg_restore)
#   config.tar.gz    .env, stacks (compose files), /etc/homeio, Samba, cloudflared, systemd units, fstab
#   appdata.tar      app data folders (STORE_APP_DATA_ROOT and <FILES_ROOT>/AppData)
#   volumes/<v>.tar  every Docker named volume
#   files.tar        everything else under FILES_ROOT (only with --all-data)
#   system/          docker inspect, container and volume lists, crontab, OS facts
#   RESTORE.md       how to put it back
#   MANIFEST         written last; sha256 of every file. No MANIFEST = incomplete backup.
#
# Docker must be reachable: without it app volumes cannot be copied and the backup
# would be incomplete, so the script stops instead of writing a MANIFEST.
#
# By default running containers are stopped while app data is copied (so app
# databases are consistent) and started again at the end, even on failure.
# --live copies without stopping them.
set -euo pipefail
# The backup holds .env files, app secrets and container variables: only root may read it.
umask 077

usage() { echo "usage: sudo $0 <destination> [--all-data] [--live]" >&2; exit 2; }
say() { printf '\n== %s\n' "$*"; }
fail() { echo "error: $*" >&2; exit 1; }

[[ $# -ge 1 ]] || usage
DEST_ROOT=$1; shift
ALL_DATA=0; LIVE=0
for arg in "$@"; do
  case $arg in
    --all-data) ALL_DATA=1 ;;
    --live) LIVE=1 ;;
    *) usage ;;
  esac
done
[[ $EUID -eq 0 ]] || fail "run as root (sudo): source files and Docker volumes belong to root"

ENV_FILE=${LEGACY_ENV:-${HOMEIO_ENV:-/opt/home-server/.env}}
[[ -f $ENV_FILE ]] || fail "no supported installation found at $ENV_FILE (set LEGACY_ENV)"

# Reads KEY from the .env without executing it: quotes and inline comments stripped.
env_value() {
  local line value
  line=$(grep -E "^(export )?$1=" "$ENV_FILE" | tail -n1) || return 0
  value=${line#*=}
  if [[ $value == \"*\"* ]]; then value=${value#\"}; value=${value%%\"*}
  elif [[ $value == \'*\'* ]]; then value=${value#\'}; value=${value%%\'*}
  else value=${value%%[[:space:]]#*}; value=${value%"${value##*[![:space:]]}"}; fi
  printf '%s' "$value"
}

DATABASE_URL=$(env_value DATABASE_URL)
STACKS_ROOT=$(env_value STORE_STACKS_ROOT); STACKS_ROOT=${STACKS_ROOT:-/var/lib/home-server/stacks}
APPDATA_ROOT=$(env_value STORE_APP_DATA_ROOT); APPDATA_ROOT=${APPDATA_ROOT:-/DATA/Apps}
FILES_ROOT=$(env_value FILES_ROOT); FILES_ROOT=${FILES_ROOT:-/DATA}
[[ -n $DATABASE_URL ]] || fail "DATABASE_URL is missing from $ENV_FILE"
command -v pg_dump >/dev/null || fail "pg_dump not found (apt install postgresql-client)"

DEST_ROOT=$(realpath -m "$DEST_ROOT")
OUT="$DEST_ROOT/legacy-backup-$(date -u +%Y%m%dT%H%M%SZ)"

# Existing folders that hold app data, without duplicates.
APPDATA_DIRS=()
for dir in "$APPDATA_ROOT" "$FILES_ROOT/AppData"; do
  [[ -d $dir ]] || continue
  dir=$(realpath "$dir")
  [[ " ${APPDATA_DIRS[*]} " == *" $dir "* ]] || APPDATA_DIRS+=("$dir")
done

# The backup must not land inside what it copies, or tar would read its own output.
inside() { [[ $1/ == "$2"/* ]]; }
for dir in "${APPDATA_DIRS[@]}" "$(realpath -m "$STACKS_ROOT")" /var/lib/docker/volumes; do
  inside "$DEST_ROOT" "$dir" && fail "destination $DEST_ROOT is inside $dir, which is being copied"
done
if [[ $ALL_DATA -eq 1 ]] && inside "$DEST_ROOT" "$(realpath "$FILES_ROOT")"; then
  fail "with --all-data the destination must be outside $FILES_ROOT (use an external disk)"
fi
inside "$DEST_ROOT" "$(realpath "$FILES_ROOT")" &&
  echo "warning: $DEST_ROOT is on the data folder; this guards against migration mistakes, not against a failing disk" >&2

mkdir -p "$DEST_ROOT"

# Space check: what will be copied against what is free, with 10% to spare.
need=0
for dir in "${APPDATA_DIRS[@]}" "$STACKS_ROOT" /var/lib/docker/volumes; do
  [[ -d $dir ]] && need=$((need + $(du -sb "$dir" 2>/dev/null | cut -f1)))
done
[[ $ALL_DATA -eq 1 ]] && need=$((need + $(du -sb "$FILES_ROOT" 2>/dev/null | cut -f1)))
free=$(df -B1 --output=avail "$DEST_ROOT" | tail -n1 | tr -d ' ')
(( free > need + need / 10 )) || fail "not enough space at $DEST_ROOT: need about $((need / 1024 / 1024)) MB, $((free / 1024 / 1024)) MB free"

command -v docker >/dev/null && docker info >/dev/null 2>&1 ||
  fail "Docker is not reachable; start it (systemctl start docker) so app volumes can be backed up"
mkdir -m 700 "$OUT"
mkdir "$OUT/system" "$OUT/volumes"
echo "backing up to $OUT"

say "system facts"
{ hostname; uname -a; cat /etc/os-release 2>/dev/null; } >"$OUT/system/os.txt"
crontab -l >"$OUT/system/crontab.txt" 2>/dev/null || true
systemctl list-unit-files 'home*' 'homeio*' --no-pager >"$OUT/system/units.txt" 2>/dev/null || true
docker ps -a --format '{{.Names}}\t{{.Image}}\t{{.Status}}\t{{.Label "com.docker.compose.project"}}' >"$OUT/system/containers.tsv"
docker volume ls -q >"$OUT/system/volumes.txt"
ids=$(docker ps -aq)
[[ -z $ids ]] || docker inspect $ids >"$OUT/system/containers.json"

say "database"
# The password goes through the environment (readable only by root on Linux), not the
# command line, where ps would show it. Percent-encoding in the URL is decoded.
DB_URL=$DATABASE_URL DB_PASSWORD=
if [[ $DATABASE_URL =~ ^(postgres(ql)?://[^:/@]+):([^@]*)@(.*)$ ]]; then
  DB_URL="${BASH_REMATCH[1]}@${BASH_REMATCH[4]}"
  DB_PASSWORD=$(printf '%b' "${BASH_REMATCH[3]//%/\\x}")
fi
PGPASSWORD=$DB_PASSWORD pg_dump --format=custom --no-owner --file="$OUT/database.dump" --dbname="$DB_URL"
pg_restore --list "$OUT/database.dump" >/dev/null || fail "the database dump does not read back"

say "configuration and compose files"
CONFIG_PATHS=()
for path in "$ENV_FILE" "$STACKS_ROOT" /etc/homeio /etc/samba /etc/cloudflared /etc/fstab /etc/hostname /etc/timezone \
  /etc/systemd/system/home-server.service /etc/systemd/system/homeio-*.service /etc/systemd/system/homeio-*.timer; do
  [[ -e $path ]] && CONFIG_PATHS+=("$path")
done
tar -czf "$OUT/config.tar.gz" --absolute-names "${CONFIG_PATHS[@]}"

# From here on containers may be stopped; whatever happens, start them again.
STOPPED=()
restart_apps() {
  if [[ ${#STOPPED[@]} -gt 0 ]]; then
    say "starting the ${#STOPPED[@]} containers that were running"
    docker start "${STOPPED[@]}" >/dev/null || echo "warning: some containers did not start; check docker ps -a" >&2
  fi
}
trap restart_apps EXIT
if [[ $LIVE -eq 0 ]]; then
  mapfile -t STOPPED < <(docker ps -q)
  if [[ ${#STOPPED[@]} -gt 0 ]]; then
    say "stopping ${#STOPPED[@]} running containers for a consistent copy"
    docker stop "${STOPPED[@]}" >/dev/null
  fi
fi

say "app data"
if [[ ${#APPDATA_DIRS[@]} -gt 0 ]]; then
  tar -cf "$OUT/appdata.tar" --absolute-names "${APPDATA_DIRS[@]}"
else
  echo "no app data folder found"
fi

say "docker volumes"
while read -r volume; do
  [[ -n $volume ]] || continue
  data=$(docker volume inspect --format '{{.Mountpoint}}' "$volume")
  [[ -d $data ]] && tar -cf "$OUT/volumes/$volume.tar" -C "$data" .
done <"$OUT/system/volumes.txt"

if [[ $ALL_DATA -eq 1 ]]; then
  say "all files under $FILES_ROOT"
  excludes=()
  for dir in "${APPDATA_DIRS[@]}"; do excludes+=("--exclude=$dir"); done
  tar -cf "$OUT/files.tar" --absolute-names "${excludes[@]}" "$(realpath "$FILES_ROOT")"
fi

restart_apps
STOPPED=()

say "checking archives"
for archive in "$OUT"/*.tar "$OUT"/*.tar.gz "$OUT"/volumes/*.tar; do
  [[ -e $archive ]] || continue
  tar -tPf "$archive" >/dev/null || fail "$archive does not read back"
done

cat >"$OUT/RESTORE.md" <<EOF
# Restoring the previous installation

Taken $(date -u +%Y-%m-%dT%H:%M:%SZ) from $(hostname) ($ENV_FILE).

1. Stop LarOS and the previous installation: \`systemctl stop lar home-server\`.
2. Database: \`pg_restore --clean --if-exists --no-owner -d "<DATABASE_URL from .env>" database.dump\`.
3. Configuration: \`tar -xzf config.tar.gz --absolute-names\` (puts back .env, stacks, service settings, Samba, units).
4. App data: stop the apps, then \`tar -xf appdata.tar --absolute-names\`.
5. Docker volumes: for each \`volumes/<name>.tar\`: \`docker volume create <name>\`, then
   \`tar -xf volumes/<name>.tar -C "\$(docker volume inspect --format '{{.Mountpoint}}' <name>)"\`.
6. Files (only if files.tar exists): \`tar -xf files.tar --absolute-names\`.
7. Start the previous installation again: \`systemctl daemon-reload && systemctl start home-server\`, then start the apps from the previous installation.
EOF

say "manifest"
sums=$(cd "$OUT" && find . -type f -print0 | sort -z | xargs -0 sha256sum)
# Written to a temporary name and renamed, so a MANIFEST is only ever complete.
printf 'lar-backup legacy 1\ncreated %s\n%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$sums" >"$OUT/.MANIFEST.partial"
mv "$OUT/.MANIFEST.partial" "$OUT/MANIFEST"

echo
du -sh "$OUT"
echo "backup complete: $OUT"
echo "next: lar migrate legacy --apply --backup $OUT"
