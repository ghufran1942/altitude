#!/bin/bash
# Build and start the sandbox, then wait until postgres accepts connections.
# A running container is shared by all worktrees: it is never removed, only
# waited for. A stopped one is replaced. --fresh: start again with empty data,
# also when the container runs.
# Connection: postgres://altitude:altitude@localhost:55432/altitude
set -euo pipefail
cd "$(dirname "$0")"

fail() { echo "$1" >&2; exit 1; }

# Each process removes only the container that it saw, by ID: the name can belong
# to the next container by now. Without -f, docker also refuses to remove a
# container that has started since. If the container has started, is gone or is
# being removed, start_container goes on.
remove_seen() {
  local error
  if ! error="$(docker rm "$@" 2>&1)"; then
    case "$error" in
      *'No such container'*|*'container is running'*|*'is already in progress'*) ;;
      *) fail "$error" ;;
    esac
  fi
}

# Goes on to the wait loop when another process provides the container: the name
# is in use, or a process that saw the new container before its start has removed
# it (the last two texts) and creates the next one.
start_container() {
  local error
  if ! error="$(docker run -d --name altitude-sandbox -p 127.0.0.1:55432:5432 altitude-sandbox 2>&1)"; then
    case "$error" in
      *'Conflict. The container name'*|*'is marked for removal'*|*'No such container'*) ;;
      *) fail "$error" ;;
    esac
  fi
}

# ID and state of the container from one query. Empty when there is none. Not
# docker ps: it can still show "running" just after a container has stopped.
# Standard error goes to a file: docker can print a warning and still succeed.
errors="$(mktemp)"
trap 'rm -f "$errors"' EXIT
if ! seen="$(docker container inspect -f '{{.Id}} {{.State.Status}}' altitude-sandbox 2>"$errors")"; then
  error="$(cat "$errors")"
  case "$error" in
    *'No such container'*) seen='' ;;
    *) fail "$error" ;;
  esac
fi
read -r id state <<< "$seen"
if [ "${1:-}" = "--fresh" ] || [ "$state" != running ]; then
  docker build -q -t altitude-sandbox . >/dev/null || exit 1
  if [ "${1:-}" = "--fresh" ] && [ -n "$id" ]; then
    remove_seen -f "$id"
  elif [ -n "$id" ]; then
    remove_seen "$id"
  fi
  start_container
fi

for _ in $(seq 1 30); do
  if docker exec altitude-sandbox pg_isready -q -h 127.0.0.1; then
    echo "ready: postgres://altitude:altitude@localhost:55432/altitude"
    exit 0
  fi
  sleep 1
done
docker logs altitude-sandbox >&2
exit 1
