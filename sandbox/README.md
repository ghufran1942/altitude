# sandbox

A local test environment: Ubuntu 24.04 with PostgreSQL 16, in Docker.
It is for tests only. Production uses `database/Dockerfile`.

| Command | What it does |
| --- | --- |
| `sandbox/run.sh` | Build and start the sandbox, if it does not run yet. Postgres listens on `localhost:55432`. `--fresh` starts again with empty data. |
| `sandbox/test-db.sh` | Apply `database/migrations/` to a new database and run `database/tests/`. |
| `docker rm -f altitude-sandbox` | Stop and remove the sandbox. |

Connection URLs:

- Application role: `postgres://altitude:altitude@localhost:55432/altitude`
- Superuser, for the Supabase import test: `postgres://postgres:postgres@localhost:55432/postgres`
