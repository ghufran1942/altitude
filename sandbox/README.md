# sandbox

A local test environment: Ubuntu 24.04 with PostgreSQL 16, in Docker.
It is for tests only. Production uses `database/Dockerfile`.

| Command | What it does |
| --- | --- |
| `sandbox/run.sh` | Build and start the sandbox, if it does not run yet, and wait up to 30 s until it is ready. Postgres listens on `localhost:55432`. `--fresh` starts again with empty data. |
| `sandbox/run-test.sh` | Test `run.sh` with a stub `docker`. Uses no container. |
| `sandbox/test-db.sh` | Run `run-test.sh`, then apply `database/migrations/` to a new database and run `database/tests/`. |
| `docker rm -f altitude-sandbox` | Stop and remove the sandbox. |

All worktrees share the one container `altitude-sandbox`. `run.sh` waits for a running
container and never removes it; only `--fresh` does. It replaces a stopped container.
If the container is not ready after 30 s, `run.sh` prints its log, exits with 1 and
leaves it in place. `--fresh` and `docker rm -f` delete the data that other worktrees use.

Connection URLs:

- Application role: `postgres://altitude:altitude@localhost:55432/altitude`
- Superuser, for the Supabase import test: `postgres://postgres:postgres@localhost:55432/postgres`
