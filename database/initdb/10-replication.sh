#!/bin/bash
# Runs once, when the postgres image creates an empty data directory.
# Creates the role the cloud standby uses to stream WAL from this server.
set -euo pipefail

if [ -z "${REPLICATION_PASSWORD:-}" ]; then
  echo "REPLICATION_PASSWORD is not set: no replication role created." >&2
  exit 0
fi

psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" \
  -v pw="$REPLICATION_PASSWORD" <<'SQL'
create role replicator with replication login password :'pw';
select pg_create_physical_replication_slot('cloud_standby');
SQL

# Only the private tunnel network may replicate. REPLICATION_CIDR is the
# tunnel subnet, for example 100.64.0.0/10 for Tailscale.
echo "host replication replicator ${REPLICATION_CIDR:-100.64.0.0/10} scram-sha-256" \
  >> "$PGDATA/pg_hba.conf"
