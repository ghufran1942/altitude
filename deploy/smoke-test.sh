#!/bin/bash
# Start the whole stack under a separate project name, test it through
# nginx, and remove it again (volumes included).
# Needs Docker and Node.js 22+ (for the built-in WebSocket).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
project=altitude-smoke
port="${SMOKE_HTTP_PORT:-18088}"

export POSTGRES_PASSWORD="$(openssl rand -hex 16)"
export JWT_SECRET="$(openssl rand -hex 32)"
export ALLOW_SIGNUP=true HTTP_PUBLISH_ADDR=127.0.0.1 HTTP_PORT="$port"
export DB_PUBLISH_ADDR=127.0.0.1 DB_PUBLISH_PORT="${SMOKE_DB_PORT:-55439}" TAG=smoke

# The dumps of the test database must not land in the real backup folder. Made
# here, so the folder belongs to this user and not to root. Real path: on macOS
# /var is a symlink, and Docker Desktop does not follow it for bind mounts.
tmp="$(cd "$(mktemp -d)" && pwd -P)"
export BACKUP_DIR="$tmp/backups"
mkdir "$BACKUP_DIR"

# --env-file /dev/null: compose would else read deploy/.env and give the test
# stack settings and secrets of the real server, such as YNAB_TOKEN.
compose() { docker compose --progress quiet -p "$project" -f "$here/compose.yml" --env-file /dev/null "$@"; }
trap 'compose down -v --remove-orphans >/dev/null 2>&1; rm -rf "$tmp"' EXIT

compose up -d --build --wait --quiet-pull >/dev/null
echo "stack healthy"
node "$here/smoke-test.mjs" "http://127.0.0.1:$port"
