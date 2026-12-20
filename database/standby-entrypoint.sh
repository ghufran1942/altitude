#!/bin/sh
# Entrypoint for the cloud standby (deploy/compose.standby.yml).
#
# On an empty data directory: copy the primary with pg_basebackup over the
# replication slot, and write standby.signal + primary_conninfo (-R). Then
# start postgres, which streams WAL from the primary and serves reads only.
#
# Once promoted (deploy/promote.sh), standby.signal is gone and the same
# entrypoint starts an ordinary primary.
set -eu

: "${PRIMARY_HOST:?set PRIMARY_HOST: the main server tunnel address}"
: "${REPLICATION_PASSWORD:?set REPLICATION_PASSWORD}"
PRIMARY_PORT="${PRIMARY_PORT:-5432}"
SLOT="${REPLICATION_SLOT:-cloud_standby}"

if [ "$(id -u)" = 0 ]; then
  mkdir -p "$PGDATA"
  chown postgres:postgres "$PGDATA"
  chmod 700 "$PGDATA"
  exec su-exec postgres "$0" "$@"
fi

if [ ! -s "$PGDATA/PG_VERSION" ]; then
  echo "standby: copying base backup from $PRIMARY_HOST:$PRIMARY_PORT (slot $SLOT)"
  until PGPASSWORD="$REPLICATION_PASSWORD" pg_basebackup \
      -h "$PRIMARY_HOST" -p "$PRIMARY_PORT" -U replicator \
      -D "$PGDATA" -X stream -S "$SLOT" -R -c fast; do
    echo "standby: primary not reachable; trying again in 5 s"
    rm -rf "${PGDATA:?}"/* 2>/dev/null || true
    sleep 5
  done
  echo "standby: base backup done"
fi

exec postgres -c config_file=/etc/postgresql/postgresql.conf
