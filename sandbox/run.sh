#!/bin/bash
# Build and start the sandbox, then wait until postgres accepts connections.
# If it already runs, do nothing. --fresh: start again with empty data.
# Connection: postgres://altitude:altitude@localhost:55432/altitude
set -euo pipefail
cd "$(dirname "$0")"
if [ "${1:-}" != "--fresh" ] && docker exec altitude-sandbox pg_isready -q -h 127.0.0.1 2>/dev/null; then
  echo "ready: postgres://altitude:altitude@localhost:55432/altitude"
  exit 0
fi
docker build -q -t altitude-sandbox . >/dev/null
docker rm -f altitude-sandbox >/dev/null 2>&1 || true
docker run -d --name altitude-sandbox -p 127.0.0.1:55432:5432 altitude-sandbox >/dev/null
for _ in $(seq 1 30); do
  if docker exec altitude-sandbox pg_isready -q -h 127.0.0.1; then
    echo "ready: postgres://altitude:altitude@localhost:55432/altitude"
    exit 0
  fi
  sleep 1
done
docker logs altitude-sandbox >&2
exit 1
