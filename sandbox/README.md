# sandbox

A local test environment: Ubuntu 24.04 with PostgreSQL 16, in Docker.
It is for tests only. Production uses `database/Dockerfile`.

| Command | What it does |
| --- | --- |
| `sandbox/run.sh` | Build and start the sandbox. Postgres listens on `localhost:55432`. |
| `sandbox/test-db.sh` | Apply `database/migrations/` to a new database and run `database/tests/`. |
| `docker rm -f altitude-sandbox` | Stop and remove the sandbox. |

Connection URL: `postgres://altitude:altitude@localhost:55432/altitude`.
