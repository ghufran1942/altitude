# Altitude database block: PostgreSQL 16 with replication settings.
# The schema is not applied here: the backend runs database/migrations/
# at start, so the schema version always matches the backend version.
FROM postgres:16-alpine

COPY postgresql.conf /etc/postgresql/postgresql.conf
COPY initdb/ /docker-entrypoint-initdb.d/
COPY standby-entrypoint.sh /usr/local/bin/standby-entrypoint.sh
COPY backup.sh /usr/local/bin/altitude-backup

CMD ["postgres", "-c", "config_file=/etc/postgresql/postgresql.conf"]
