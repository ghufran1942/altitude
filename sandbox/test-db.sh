#!/bin/bash
# Apply database/migrations/ to a new empty database in the sandbox and run
# database/tests/. Starts the sandbox if it is not running.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"

docker exec altitude-sandbox pg_isready -q -h 127.0.0.1 2>/dev/null || "$root/sandbox/run.sh" >/dev/null

db="schema_test_$$"
q() { docker exec -i -e PGPASSWORD=altitude altitude-sandbox \
        psql -h 127.0.0.1 -U altitude -v ON_ERROR_STOP=1 -q "$@"; }
q -d altitude -c "create database $db" >/dev/null
trap 'q -d altitude -c "drop database if exists $db" >/dev/null' EXIT

for f in "$root"/database/migrations/*.sql; do
  q -d "$db" < "$f"
done
for f in "$root"/database/tests/*.sql; do
  q -d "$db" < "$f" 2>&1 | sed 's/^psql:<stdin>:[0-9]*: NOTICE:  /  /'
  echo "pass $(basename "$f")"
done
