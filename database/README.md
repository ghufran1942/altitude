# database

The Altitude database block: PostgreSQL 16.

| Path | What it is |
| --- | --- |
| `migrations/` | The schema, as numbered sqlx migrations. The backend applies them at start. |
| `Dockerfile` | The container image: `postgres:16-alpine` with `postgresql.conf` and the init scripts. |
| `postgresql.conf` | Server settings, including streaming replication to the cloud standby. |
| `initdb/` | Scripts that run once on an empty data directory. They create the `replicator` role and slot. |
| `standby-entrypoint.sh` | Entrypoint of the cloud standby: copies the primary, then streams from it. |
| `backup.sh` | The `backup` service: a `pg_dump` file every 24 hours, kept 14 days. |
| `legacy-supabase/` | The v1 Supabase schema. The data migration reads data that has this shape. |

## Environment

| Variable | Use |
| --- | --- |
| `POSTGRES_USER`, `POSTGRES_PASSWORD`, `POSTGRES_DB` | The application database and its owner. |
| `REPLICATION_PASSWORD` | Password of the `replicator` role. If empty, no role is created. |
| `REPLICATION_CIDR` | Subnet allowed to replicate. Default `100.64.0.0/10` (Tailscale). |

## Add a schema change

1. Add a new file `migrations/NNNN_<name>.sql` with the next number. Never edit a file that has been applied.
2. Restart the backend. It applies the new file in one transaction.
