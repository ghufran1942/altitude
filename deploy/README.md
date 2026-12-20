# deploy

How to run Altitude's three blocks on the main server, with Docker Compose.

| Block | Image | Published |
| --- | --- | --- |
| `frontend` | nginx with the built app; forwards `/api` to the backend | `HTTP_PORT` (default 8080) |
| `backend` | Rust API (`backend/Dockerfile`) | nothing |
| `db` | PostgreSQL 16 (`database/Dockerfile`) | `DB_PUBLISH_ADDR:5432`, default `127.0.0.1` only |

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

The stack serves plain HTTP. Put HTTPS in front of it with one of these:

- Cloudflare Tunnel or Tailscale Funnel: no open port on your router.
- A reverse proxy on the host, such as Caddy, that gets a certificate automatically.

The native apps need HTTPS. Set their `VITE_API_URL` to the public HTTPS address, and keep `CORS_ORIGINS` as in `.env.example`.

## Backup server (cloud)

Not set up yet. Step 6 of the v2 plan adds it: streaming replication to a cloud standby, nightly backups and a failover runbook.

## Test the stack

```bash
deploy/smoke-test.sh
```

It starts the stack under the project name `altitude-smoke`, tests the web app, the API and the WebSocket through nginx, and removes everything again. It needs Node.js 22 or later.
