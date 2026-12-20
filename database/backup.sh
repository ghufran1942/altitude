#!/bin/sh
# Logical backups with pg_dump, in custom format (restore with pg_restore).
# Runs as the `backup` service in deploy/compose*.yml.
#
#   PGHOST, PGUSER, PGPASSWORD, PGDATABASE   the database to dump
#   BACKUP_DIR            where dumps go (default /backups)
#   BACKUP_EVERY_HOURS    time between dumps (default 24)
#   BACKUP_KEEP_DAYS      delete dumps older than this (default 14)
#   BACKUP_ONCE=1         make one dump and exit
set -eu
dir="${BACKUP_DIR:-/backups}"
every="${BACKUP_EVERY_HOURS:-24}"
keep="${BACKUP_KEEP_DAYS:-14}"
mkdir -p "$dir"
# The container runs as root. Give each dump the owner of the backup folder,
# so the server's own user can read, copy and delete it.
owner="$(stat -c '%u:%g' "$dir")"

while :; do
  file="$dir/altitude-$(date -u +%Y%m%dT%H%M%SZ).dump"
  # Write to .part first, so a half-written file never looks like a backup.
  if pg_dump -Fc -f "$file.part" && mv "$file.part" "$file"; then
    chown "$owner" "$file" 2>/dev/null || true
    echo "backup: wrote $file ($(du -h "$file" | cut -f1))"
  else
    echo "backup: FAILED; trying again in 5 minutes" >&2
    rm -f "$file.part"
    [ "${BACKUP_ONCE:-}" = 1 ] && exit 1
    sleep 300
    continue
  fi
  find "$dir" -name 'altitude-*.dump' -mtime +"$keep" -print -delete | sed 's/^/backup: removed /'
  [ "${BACKUP_ONCE:-}" = 1 ] && exit 0
  sleep $((every * 3600))
done
