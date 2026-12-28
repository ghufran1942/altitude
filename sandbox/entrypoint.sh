#!/bin/bash
# Create a throwaway cluster and start postgres in the foreground.
# Database "altitude", owner "altitude", password "altitude". Superuser
# "postgres", password "postgres", for tests that build a fake Supabase
# database. Test use only.
set -euo pipefail

if [ ! -s "$PGDATA/PG_VERSION" ]; then
  initdb -D "$PGDATA" -U postgres --auth-local=trust --auth-host=scram-sha-256 >/dev/null
  echo "host all all 0.0.0.0/0 scram-sha-256" >> "$PGDATA/pg_hba.conf"
  pg_ctl -D "$PGDATA" -o "-c listen_addresses=''" -w start >/dev/null
  psql -v ON_ERROR_STOP=1 -U postgres -q <<'SQL'
alter role postgres password 'postgres';
create role altitude login createdb password 'altitude';
create database altitude owner altitude;
SQL
  pg_ctl -D "$PGDATA" -m fast -w stop >/dev/null
fi

# Checks of several worktrees share the server, so it allows more than the 100 of PostgreSQL (D-71).
exec postgres -D "$PGDATA" -c listen_addresses='*' -c max_connections=300
