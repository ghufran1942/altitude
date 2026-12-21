# deploy

How to run Altitude's three blocks with Docker Compose: on the main server (local), and on the backup server (cloud) as a hot standby.

| Block | Image | Published |
| --- | --- | --- |
| `frontend` | nginx with the built app; forwards `/api` to the backend | `HTTP_PORT` (default 8080) |
| `backend` | Rust API (`backend/Dockerfile`) | nothing |
| `db` | PostgreSQL 16 (`database/Dockerfile`) | `DB_PUBLISH_ADDR:5432`, default `127.0.0.1` only |

## Everything in one command

The root `compose.yml` includes `deploy/compose.yml`, `affine/compose.yml` and `tunnel/compose.yml` as one Compose project, `altitude`. Each stack keeps its own `.env`. Make those first (this guide, `affine/README.md`, `tunnel/README.md`), then, in the repository root:

```bash
cp .env.example .env                 # turns the tunnel on; leave it out on a machine with no tunnel
docker compose up -d --build --wait
```

The commands in this guide still work: `docker compose -f deploy/compose.yml …` acts on Altitude's services only. Compose then reports AFFiNE and the tunnel as "orphan containers". That is expected. **Never add `--remove-orphans` to them:** it deletes the AFFiNE and tunnel containers.

## Main server (local)

Requirements: Docker Engine with the Compose plugin, and a clone of this repository.

1. Make the settings file:
   ```bash
   cp deploy/.env.example deploy/.env
   ```
2. In `deploy/.env`, set `POSTGRES_PASSWORD` and `JWT_SECRET`. Use `openssl rand -hex 32` for each.
3. Build and start the stack:
   ```bash
   docker compose -f deploy/compose.yml --env-file deploy/.env up -d --build --wait
   ```
4. Create your user:
   ```bash
   docker compose -f deploy/compose.yml --env-file deploy/.env exec -e ALTITUDE_PASSWORD='<password>' \
     backend altitude-backend create-user --email you@example.com
   ```
5. Open `http://<server>:8080`.

The backend applies the database migrations each time it starts.

### Update to a new version

```bash
git pull
docker compose -f deploy/compose.yml --env-file deploy/.env up -d --build --wait
```

### Move data from Supabase (v1)

Run this once, after step 3:

```bash
docker compose -f deploy/compose.yml --env-file deploy/.env exec \
  backend altitude-backend import-supabase --from '<Supabase connection string>'
```

`backend/README.md` explains what the import copies and how passwords carry over.

### HTTPS

The stack serves plain HTTP on `127.0.0.1:8080`. The Cloudflare Tunnel in `tunnel/` gives it its public HTTPS address, `https://altitude.<your-domain>`, with no open port on your router. See `tunnel/README.md`.

The native apps need HTTPS. Set their `VITE_API_URL` to the public HTTPS address, and keep `CORS_ORIGINS` as in `.env.example`.

## Backups

Each server runs a `backup` service. It writes a `pg_dump` file every 24 hours to `BACKUP_DIR` (default `deploy/backups/`) and deletes files older than `BACKUP_KEEP_DAYS` (default 14). The cloud server's standby writes its own dumps, and `offsite/` copies the main server's dumps to the cloud server as well. See `offsite/README.md`.

Make the folder yourself before the first start (`mkdir -p deploy/backups`). Each dump gets the owner of the folder. If Docker makes the folder, it belongs to root.

To restore a dump into an empty database:

```bash
docker compose -f deploy/compose.yml --env-file deploy/.env exec -T db \
  pg_restore -U altitude -d altitude --clean --if-exists < deploy/backups/altitude-<time>.dump
```

## Backup server (cloud)

The cloud server runs the same three blocks. Its database is a hot standby: PostgreSQL streaming replication copies every change from the main server within about a second. Until you promote it, the cloud database is read-only:

- The app on the cloud server shows the data, but it cannot save.
- Nobody can sign in there, because a sign-in writes a session.
- `GET /readyz` returns `"role": "standby"`.

### Set up the tunnel

The main server's database must never be on the public internet. Connect the two servers with a private tunnel, for example Tailscale:

1. Install Tailscale on both servers and sign in to the same tailnet.
2. On the main server, find the tunnel address: `tailscale ip -4`, for example `100.101.102.103`.

### Prepare the main server

1. In the main server's `deploy/.env`, set:
   - `REPLICATION_PASSWORD`: a new secret (`openssl rand -hex 32`).
   - `REPLICATION_CIDR`: the tunnel subnet. For Tailscale, keep `100.64.0.0/10`.
   - `DB_PUBLISH_ADDR`: the main server's tunnel address.
2. Restart the stack: `docker compose -f deploy/compose.yml --env-file deploy/.env up -d --wait`.

The replication role and slot are made only when the database is first created. If your main database already existed without `REPLICATION_PASSWORD`, make them by hand:

```bash
docker compose -f deploy/compose.yml --env-file deploy/.env exec db psql -U altitude -d altitude -c \
  "create role replicator with replication login password '<REPLICATION_PASSWORD>';
   select pg_create_physical_replication_slot('cloud_standby');"
docker compose -f deploy/compose.yml --env-file deploy/.env exec db sh -c \
  "echo 'host replication replicator 100.64.0.0/10 scram-sha-256' >> \$PGDATA/pg_hba.conf"
docker compose -f deploy/compose.yml --env-file deploy/.env restart db
```

### Start the cloud server

1. Clone this repository on the cloud server.
2. Make the settings file: `cp deploy/.env.standby.example deploy/.env.standby`.
3. In `deploy/.env.standby`, copy `POSTGRES_PASSWORD`, `JWT_SECRET` and `REPLICATION_PASSWORD` from the main server. Set `PRIMARY_HOST` to the main server's tunnel address.
4. Start the stack:
   ```bash
   docker compose -f deploy/compose.standby.yml --env-file deploy/.env.standby up -d --build --wait
   ```
   The first start copies the whole database. Then it streams changes.
5. Check that it streams. On the main server:
   ```bash
   docker compose -f deploy/compose.yml --env-file deploy/.env exec db \
     psql -U altitude -d altitude -c "select client_addr, state, replay_lag from pg_stat_replication"
   ```
   The `state` must be `streaming`.

`JWT_SECRET` must be the same on both servers. Then a user who is signed in stays signed in after a failover.

If the cloud server is down for long, the main server keeps up to 10 GB of changes for it (`max_slot_wal_keep_size`). Past that, rebuild the standby: on the cloud server, run `docker compose -f deploy/compose.standby.yml --env-file deploy/.env.standby down -v`, then start it again.

## Failover: the main server is down

Do this only when the main server is down or cannot be reached, and you do not expect it back soon.

1. On the cloud server, promote the standby:
   ```bash
   deploy/promote.sh
   ```
   It prints the time of the last change it received from the main server. Changes after that time are lost.
2. Start the tunnel connector on the cloud server, and stop it on the main server if you can reach it. See "Failover" in `tunnel/README.md`. DNS does not change.
3. Check `https://<domain>/readyz`. It must return `"role": "primary"`.

Users who are signed in stay signed in. The apps reconnect by themselves.

**Warning:** do not start the old main server's stack again as it is. It still thinks it is the primary, so two servers would accept writes and the data would split. Follow "Failback" first.

## Failback: return to the main server

When the main server works again, make it a standby of the cloud server, then switch the roles back at a quiet time. These steps are written down but not covered by `ha-test.sh`: rehearse them once before you need them.

1. On the main server, stop the stack and delete its old database:
   ```bash
   docker compose -f deploy/compose.yml --env-file deploy/.env down -v
   ```
2. On the cloud server, which is now the primary:
   1. Make a replication slot for the main server:
      ```bash
      docker compose -f deploy/compose.standby.yml --env-file deploy/.env.standby exec db \
        psql -U altitude -d altitude -c "select pg_create_physical_replication_slot('cloud_standby')"
      ```
   2. In `deploy/.env.standby`, set `DB_PUBLISH_ADDR` to the cloud server's tunnel address. Then run `up -d --wait` again.
3. On the main server, make `deploy/.env.standby` from `.env.standby.example`, with `PRIMARY_HOST` set to the cloud server's tunnel address. Start it as a standby:
   ```bash
   docker compose -f deploy/compose.standby.yml --env-file deploy/.env.standby up -d --build --wait
   ```
4. When it streams, stop the cloud stack (`docker compose -f deploy/compose.standby.yml --env-file deploy/.env.standby stop`). Then run `deploy/promote.sh` on the main server, and point DNS back at it.
5. The main server now runs from `compose.standby.yml`. After promotion that file runs a normal primary, so you can keep it. Make the slot for the cloud server on it, as in step 2.1, and set `DB_PUBLISH_ADDR` to its tunnel address.
6. Rebuild the cloud server as a standby: run `docker compose -f deploy/compose.standby.yml --env-file deploy/.env.standby down -v` there, then follow "Start the cloud server".

## Test the failover

```bash
deploy/ha-test.sh
```

It runs a "main" and a "cloud" stack on this machine and checks 16 things: replication, the read-only standby, backups, then failover with `promote.sh`. It removes everything at the end. Run it before you change anything in `database/` or `deploy/`.

## Test the stack

```bash
deploy/smoke-test.sh
```

It starts the stack under the project name `altitude-smoke`, tests the web app, the API and the WebSocket through nginx, and removes everything again. It needs Node.js 22 or later.
