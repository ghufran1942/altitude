#!/bin/bash
# Restore AFFiNE from one backup: a database dump and its file archive.
#
#   affine/restore.sh backups/affine-20261220T030000Z.dump
#
# 1. Stops AFFiNE, the backup service, the database and the search indexer.
# 2. Moves the current data folder aside to <data>.before-restore-<time>.
#    Nothing is deleted: to undo, stop the stack and move it back.
# 3. Starts an empty database and loads the dump into it.
# 4. Unpacks the uploaded files from <name>.files.tar.gz.
# 5. Starts a rebuild of the search index: the dump marks the workspaces as
#    indexed, but the new index is empty. Empties Redis (cache and job queues
#    only), so the auto-indexer starts again at the first workspace.
# 6. Starts AFFiNE again. Altitude and the tunnel are not touched.
#
# config/private.key is restored: the database holds data encrypted with it
# (AI provider keys) and tokens signed with it. A different key is kept as
# private.key.before-restore. config.json is not replaced: the copy in the
# archive is written next to it as config.json.from-backup, to compare by hand.
set -euo pipefail
cd "$(dirname "$0")"

# The two folders from .env, as Compose reads them: values already set in the
# shell win. Only these two: the stack runs in the root project with Altitude,
# and exported values such as POSTGRES_PASSWORD would override deploy/.env.
if [ -f .env ]; then
  while IFS='=' read -r key value; do
    case $key in AFFINE_DATA_DIR|AFFINE_CONFIG_DIR) ;; *) continue ;; esac
    [ -n "${!key+x}" ] || export "$key=$value"
  done < .env
fi

# compose.yml shares the project "altitude" with Altitude and the tunnel.
# Altitude's containers are not in this file: do not warn about them.
export COMPOSE_IGNORE_ORPHANS=true

dump="${1:?usage: restore.sh <backup .dump file>}"
[ -f "$dump" ] || { echo "restore: no such file: $dump" >&2; exit 1; }
archive="${dump%.dump}.files.tar.gz"
[ -f "$archive" ] || { echo "restore: missing file archive: $archive" >&2; exit 1; }

abs() { (cd "$(dirname "$1")" && echo "$(pwd -P)/$(basename "$1")"); }
dump="$(abs "$dump")"
archive="$(abs "$archive")"
mkdir -p "${AFFINE_DATA_DIR:-./data}" "${AFFINE_CONFIG_DIR:-./config}"
data="$(cd "${AFFINE_DATA_DIR:-./data}" && pwd -P)"
config="$(cd "${AFFINE_CONFIG_DIR:-./config}" && pwd -P)"
image=pgvector/pgvector:pg16

echo "restore: from $(basename "$dump")"
docker compose stop affine affine-backup >/dev/null 2>&1 || true
# Remove the containers that mount the data folder, so they mount the new one.
docker compose stop postgres indexer >/dev/null 2>&1 || true
docker compose rm -f postgres indexer >/dev/null 2>&1 || true

if [ -n "$(ls -A "$data" 2>/dev/null)" ]; then
  aside="$data.before-restore-$(date -u +%Y%m%dT%H%M%SZ)"
  mv "$data" "$aside"
  echo "restore: current data moved to $aside"
fi
mkdir -p "$data/storage"

echo "restore: starting an empty database"
docker compose up -d postgres >/dev/null
for _ in $(seq 1 60); do
  docker compose exec -T postgres pg_isready -h 127.0.0.1 -U affine -d affine >/dev/null 2>&1 && break
  sleep 2
done

echo "restore: loading the dump"
docker compose run --rm --no-deps -v "$dump":/restore/db.dump:ro --entrypoint pg_restore affine-backup \
  -h postgres -U affine -d affine --clean --if-exists --no-owner --no-privileges /restore/db.dump

echo "restore: unpacking the uploaded files"
docker run --rm -v "$archive":/restore/files.tar.gz:ro -v "$data/storage":/storage -v "$config":/config \
  --entrypoint sh "$image" -c '
    set -e
    mkdir -p /tmp/x && tar -xzf /restore/files.tar.gz -C /tmp/x
    [ -d /tmp/x/storage ] && cp -a /tmp/x/storage/. /storage/
    [ -f /tmp/x/config/config.json ] && cp /tmp/x/config/config.json /config/config.json.from-backup
    if [ -f /tmp/x/config/private.key ]; then
      if [ -f /config/private.key ] && ! cmp -s /tmp/x/config/private.key /config/private.key; then
        cp -p /config/private.key /config/private.key.before-restore
      fi
      cp -p /tmp/x/config/private.key /config/private.key
    fi
    exit 0'

echo "restore: starting a rebuild of the search index"
docker compose exec -T postgres psql -U affine -d affine -q -v ON_ERROR_STOP=1 \
  -c 'update workspaces set indexed = false'
docker compose up -d redis >/dev/null
docker compose exec -T redis redis-cli FLUSHALL >/dev/null

echo "restore: starting AFFiNE"
docker compose up -d affine affine-backup >/dev/null
echo "restore: done. Check that you can sign in and open your documents."
echo "restore: search fills again within minutes (the auto-indexer runs every 30 seconds)."
