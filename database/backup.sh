#!/bin/sh
# Logical backups with pg_dump, in custom format (restore with pg_restore).
# Runs as the `backup` service in deploy/compose*.yml and the `affine-backup`
# service in affine/compose.yml.
#
#   PGHOST, PGUSER, PGPASSWORD, PGDATABASE   the database to dump
#   BACKUP_DIR            where dumps go (default /backups)
#   BACKUP_EVERY_HOURS    time between dumps (default 24)
#   BACKUP_KEEP_DAYS      delete dumps older than this (default 14)
#   BACKUP_ONCE=1         make one dump and exit
#   BACKUP_NAME           file name prefix (default altitude)
#   BACKUP_FILES          optional folder to archive next to each dump, as
#                         <name>-<time>.files.tar.gz (for uploaded files that
#                         live outside the database). It is archived after the
#                         dump, so it holds every file the dump refers to.
set -eu
dir="${BACKUP_DIR:-/backups}"
every="${BACKUP_EVERY_HOURS:-24}"
keep="${BACKUP_KEEP_DAYS:-14}"
name="${BACKUP_NAME:-altitude}"
files="${BACKUP_FILES:-}"
mkdir -p "$dir"
# Backups hold password hashes and, for AFFiNE, the server's private key:
# only the owner may read them.
umask 077
# The container runs as root. Give each dump the owner of the backup folder,
# so the server's own user can read, copy and delete it.
owner="$(stat -c '%u:%g' "$dir")"

while :; do
  stamp="$dir/$name-$(date -u +%Y%m%dT%H%M%SZ)"
  file="$stamp.dump"
  archive="$stamp.files.tar.gz"
  # Write to .part first, so a half-written file never looks like a backup.
  if pg_dump -Fc -f "$file.part" && mv "$file.part" "$file" &&
     { [ -z "$files" ] || { tar -czf "$archive.part" -C "$files" . && mv "$archive.part" "$archive"; }; }; then
    for f in "$file" "$archive"; do
      [ -f "$f" ] || continue
      chown "$owner" "$f" 2>/dev/null || true
      echo "backup: wrote $f ($(du -h "$f" | cut -f1))"
    done
  else
    echo "backup: FAILED; trying again in 5 minutes" >&2
    rm -f "$file.part" "$archive.part" "$file"
    [ "${BACKUP_ONCE:-}" = 1 ] && exit 1
    sleep 300
    continue
  fi
  find "$dir" \( -name "$name-*.dump" -o -name "$name-*.files.tar.gz" \) -mtime +"$keep" -print -delete |
    sed 's/^/backup: removed /'
  [ "${BACKUP_ONCE:-}" = 1 ] && exit 0
  sleep $((every * 3600))
done
