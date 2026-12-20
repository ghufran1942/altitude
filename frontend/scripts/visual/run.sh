#!/bin/bash
# Build the app (local-only mode), serve it, and take screenshots in Docker.
#   scripts/visual/run.sh <outDir>                take screenshots
#   scripts/visual/run.sh <outDir> <baselineDir>  take them and compare
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
app="$(cd "$here/../.." && pwd)"
out="$(mkdir -p "$1" && cd "$1" && pwd -P)"
base="${2:+$(cd "$2" && pwd -P)}"
port=4179
image=mcr.microsoft.com/playwright:v1.52.0-noble

(cd "$app" && VITE_API_URL= npx vite build --logLevel error)
# A plain static server: vite preview refuses the host name host.docker.internal.
python3 -m http.server "$port" --bind 127.0.0.1 --directory "$app/dist" >/dev/null 2>&1 &
server=$!
trap 'kill $server 2>/dev/null || true' EXIT
for _ in $(seq 1 30); do curl -sf "http://127.0.0.1:$port" >/dev/null && break; sleep 0.5; done

mounts=(-v "$here":/visual:ro -v "$out":/out)
[ -n "$base" ] && mounts+=(-v "$base":/base:ro)
docker run --rm --add-host=host.docker.internal:host-gateway "${mounts[@]}" -v altitude-visual-npm:/deps "$image" bash -c "
  set -e
  cd /deps && [ -d node_modules/pixelmatch ] || npm i -s --no-audit --no-fund playwright@1.52.0 pixelmatch@6 pngjs@7 >/dev/null
  cp /visual/*.mjs /deps/
  node /deps/shoot.mjs http://host.docker.internal:$port /out
  if [ -d /base ]; then node /deps/compare.mjs /base /out /out/diff; fi
"
