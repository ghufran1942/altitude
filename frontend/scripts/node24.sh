#!/bin/bash
# Run a command with Node 24 in Docker, for the Capacitor 9 CLI, which needs
# Node 24 or newer. The rest of the project keeps using the Node on this machine.
#
#   scripts/node24.sh npx cap sync
#   scripts/node24.sh sh -c 'npm run build && npx cap sync'
#
# The container gets its own node_modules (Linux builds of esbuild and others)
# in .node24/node_modules, so the host's node_modules is not touched. It runs
# npm ci again only when package-lock.json changes. Files it writes belong to
# you, not to root.
set -euo pipefail
app="$(cd "$(dirname "$0")/.." && pwd -P)"
image="${NODE24_IMAGE:-node:24-bookworm-slim}"
[ $# -gt 0 ] || { echo "usage: scripts/node24.sh <command> [args...]" >&2; exit 2; }

mkdir -p "$app/.node24/node_modules" "$app/.node24/home"
# An account for your user id: Node's os.userInfo() fails without one.
printf 'root:x:0:0::/root:/bin/sh\nme:x:%s:%s::/app/.node24/home:/bin/bash\n' "$(id -u)" "$(id -g)" > "$app/.node24/passwd"
printf 'root:x:0:\nme:x:%s:\n' "$(id -g)" > "$app/.node24/group"
tty=(-i); [ -t 0 ] && [ -t 1 ] && tty=(-it)
docker run --rm "${tty[@]}" \
  --user "$(id -u):$(id -g)" -e HOME=/app/.node24/home \
  -v "$app/.node24/passwd":/etc/passwd:ro -v "$app/.node24/group":/etc/group:ro \
  -v "$app":/app -v "$app/.node24/node_modules":/app/node_modules -w /app \
  "$image" bash -c '
    set -e
    stamp=.node24/lock.sha
    sum=$(sha256sum package-lock.json | cut -d" " -f1)
    if [ "$(cat "$stamp" 2>/dev/null)" != "$sum" ]; then
      echo "node24: installing packages for Node $(node --version)"
      npm ci --no-audit --no-fund --loglevel=error
      npx cap telemetry off >/dev/null   # no usage data to Capacitor
      echo "$sum" > "$stamp"
    fi
    exec "$@"
  ' node24 "$@"
