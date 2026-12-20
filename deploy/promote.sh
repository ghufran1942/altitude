#!/bin/bash
# Failover: make the cloud standby the primary. Run on the cloud server,
# ONLY when the main server is down or cut off. See deploy/README.md.
#
#   deploy/promote.sh [--env-file deploy/.env.standby] [-p altitude-standby]
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
env_file="$here/.env.standby"
project=altitude-standby
while [ $# -gt 0 ]; do
  case "$1" in
    --env-file) env_file="$2"; shift 2 ;;
    -p) project="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
compose() { docker compose --progress quiet -p "$project" -f "$here/compose.standby.yml" --env-file "$env_file" "$@"; }
sql() { compose exec -T db psql -U altitude -d altitude -tAc "$1"; }

if [ "$(sql 'select pg_is_in_recovery()')" != t ]; then
  echo "promote: this database is already a primary; nothing to do"
  exit 0
fi

echo "promote: last change received from the main server: $(sql 'select pg_last_xact_replay_timestamp()')"
[ "$(sql 'select pg_promote(wait => true, wait_seconds => 60)')" = t ] || { echo "promote: FAILED" >&2; exit 1; }
echo "promote: database is now a primary"

# The backend applies migrations at start; restart it on the new primary.
compose restart backend >/dev/null
compose up -d --wait backend >/dev/null
echo "promote: backend restarted"
echo
echo "Next: point DNS (or the tunnel) at this server. Before the old main server"
echo "starts again, follow 'Failback' in deploy/README.md, or two servers will accept writes."
