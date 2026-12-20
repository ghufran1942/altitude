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

compose() { docker compose --progress quiet -p "$project" -f "$here/compose.yml" "$@"; }
trap 'compose down -v --remove-orphans >/dev/null 2>&1' EXIT

compose up -d --build --wait --quiet-pull >/dev/null
echo "stack healthy"
node "$here/smoke-test.mjs" "http://127.0.0.1:$port"
