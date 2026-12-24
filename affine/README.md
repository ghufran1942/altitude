# AFFiNE

AFFiNE (notes, documents, whiteboards), self-hosted.
The root `compose.yml` includes `affine/compose.yml`, so AFFiNE runs in one Compose project, `altitude`, with Altitude: `docker compose up -d` in the repository root starts both. The Cloudflare Tunnel runs on its own (`../tunnel/README.md`).
AFFiNE still shares no network, database or settings with Altitude. Commands in this folder (`docker compose …`, `./restore.sh`, `./reset-password.sh`) act on AFFiNE's services only. Compose reports Altitude's containers as "orphan containers": that is expected. Never add `--remove-orphans`, because it deletes them. It uses the same backup script as Altitude: `../database/backup.sh`.

`compose.yml` follows the official template of AFFiNE v0.27.4. Lines marked `CHANGED` differ from it:

- **Backup service (added), named `affine-backup`**, because Altitude has a service named `backup` in the same project. It writes a database dump and an archive of the uploaded files and `config/`. The files have mode 600: they hold password hashes and the server's private key. See "Backups".
- **Database health check over TCP.** During its first start, the database answers on its socket before it is ready, so the official check passes too early.
- **The database has a password** (official: `trust`, no password). `POSTGRES_PASSWORD` in `.env` is required.
- **The search indexer is on** (official: off), with an added `indexer` service (Manticore Search `10.1.0`, the version AFFiNE's own CI tests `0.27.4` with). Its data is in `data/manticore/`. It is not backed up: AFFiNE rebuilds it from the database.
- **Sign-up is off** (official: on). `config.example.json` sets `auth.allowSignup` and `auth.allowSignupForOauth` to `false`. Only the admin account exists.
- **Fixed versions.** AFFiNE `0.27.4` (official: `stable`, which moves with each release) and `redis:8` (official: no tag).
- **The port is published on `127.0.0.1` only.** The official template publishes it on every network interface. The Cloudflare Tunnel in `../tunnel/` gives AFFiNE its public HTTPS address, `https://notes.<your-domain>`.
- **`config.example.json` trusts Cloudflare's client-address header** (`auth.trustedCloudflareHeaders`). Behind the tunnel, every request comes from `127.0.0.1`, so without this setting the limits on repeated login attempts would treat all visitors as one. The setting is safe only while the port is reachable through the tunnel alone.
- **Version, port and folders come from `.env`.** This also lets `backup-test.sh` run next to a real installation.
- **Project name `altitude`** (official: `affine`), the name in the root `compose.yml`. Commands run in this folder then reach the same containers. Under another name they would start a second AFFiNE on the same data folders.
- **No fixed container names.** Use `docker compose exec postgres …` in place of the official docs' `docker exec affine_postgres …`.

## Setup on the server

Run these commands in `affine/` in the repository checkout. The checkout must stay on the server, because the backup service mounts `../database/backup.sh`.

1. Make the folders yourself. If Docker makes them, they belong to root.
   ```bash
   mkdir -p config data backups
   ```
2. Copy the examples, then change what you need.
   ```bash
   cp .env.example .env && chmod 600 .env
   cp config.example.json config/config.json
   ```
   In `.env`, set `POSTGRES_PASSWORD` to the output of `openssl rand -hex 32`. Keep a copy in your password manager: a restore on a new server needs it.
   In `config/config.json`, set `server.externalUrl` to `https://notes.<your-domain>`.
3. Start the stack.
   ```bash
   docker compose up -d
   ```
   This starts AFFiNE only. To start everything, run `docker compose up -d` in the repository root.
   The first start takes about 1 to 3 minutes. The migration job runs, then the server starts.
4. Set up the tunnel (`../tunnel/README.md`). Then open `https://notes.<your-domain>/`. The first visit goes to `/admin/setup`, where you create the admin account: do this at once, because until then anyone who opens the address could create it. Server settings are at `/admin/settings`.
5. In AFFiNE Desktop, open the workspace list at the top left, add your server, and sign in. Make each workspace on the server: a local workspace stays on one device.

## Backups

The `backup` service writes two files every `BACKUP_EVERY_HOURS` (default 24) to `BACKUP_DIR` (default `affine/backups/`):

| File | Holds |
|---|---|
| `affine-<time>.dump` | The database: users, workspaces, documents (`pg_dump -Fc`). |
| `affine-<time>.files.tar.gz` | `storage/` (uploaded files and images) and `config/`. |

- A backup is complete only with both files. A database restore alone does not bring back uploaded files.
- The service deletes files older than `BACKUP_KEEP_DAYS` (default 14).
- Each file gets the owner of the backup folder.
- If a backup fails, the service tries again after 5 minutes.

To make one backup now:

```bash
docker compose run --rm -e BACKUP_ONCE=1 affine-backup
```

These files are on the same server as the data. `../offsite/` copies them to the cloud server. See `../offsite/README.md`.

## Restore

```bash
./restore.sh backups/affine-20261220T030000Z.dump
```

The script does these steps:

1. It stops AFFiNE.
2. It moves the current `data/` to `data.before-restore-<time>/`. Nothing is deleted.
3. It loads the dump into an empty database and unpacks the uploaded files.
4. It marks every workspace as not indexed and empties Redis (cache and job queues only), so AFFiNE rebuilds the search index.
5. It starts the stack again.

After the restore, AFFiNE rebuilds the search index. The auto-indexer adds the workspaces within minutes. Limit: it skips a workspace in which no page was added, removed or renamed in the last 180 days. Such a workspace is indexed again at its next change of that kind.

The script does not replace `config.json`. It writes the copy from the backup next to it as `config.json.from-backup`, so you can compare the two.

To undo a restore: run `docker compose down`, move `data.before-restore-<time>/` back to `data/`, and run `docker compose up -d`.

## Forgot your password

The server sends no email (decided: one user), so "Forgot password" in the app cannot help. Set a new password on the server instead:

```bash
./reset-password.sh you@example.com
```

The script asks for the new password twice (8 to 32 characters). AFFiNE's own library in the server container hashes it, and the script writes the hash to the database.

## Database password

The database sets `POSTGRES_PASSWORD` only at its first start, on an empty `data/postgres`. To change it later:

1. Run this command:
   ```bash
   docker compose exec postgres psql -U affine -d affine -c "ALTER USER affine PASSWORD '<new>'"
   ```
2. Set the same value in `.env`.
3. Run `docker compose up -d`. AFFiNE and the backup service restart with the new password.

## Upgrade

The version changes only when you change `AFFINE_VERSION`. Image tags have no `v`: use `0.27.4`, not `v0.27.4`.

1. Read the release notes: https://github.com/toeverything/AFFiNE/releases
2. Compare the official compose file of the new version with `compose.yml`, and copy any changes into it:
   ```bash
   curl -sL -o /tmp/affine-new.yml https://github.com/toeverything/AFFiNE/releases/download/v<new>/docker-compose.yml
   diff -u compose.yml /tmp/affine-new.yml
   ```
3. Test backup and restore on the new version first. This does not touch your data:
   ```bash
   AFFINE_VERSION=<new> ./backup-test.sh
   ```
   Go on only if it prints `all passed`.
4. Make a backup: `docker compose run --rm -e BACKUP_ONCE=1 affine-backup`
5. Set `AFFINE_VERSION=<new>` in `.env`.
6. Run `docker compose pull`, then `docker compose up -d`. The migration job updates the database.
7. Check that you can sign in, open documents and upload a file.

To go back: set the old version in `.env` and run `./restore.sh` with the backup from step 4. An older version cannot always read a database that a newer one migrated.

## Test

```bash
./backup-test.sh
```

The test runs a real AFFiNE stack in a temporary folder, on port 13011, under its own project name. It does these steps:

1. It creates the admin and an uploaded file. It checks that sign-up is refused and that the database refuses wrong passwords.
2. It makes a backup.
3. It changes the data.
4. It restores the backup.
5. It checks that the admin can sign in, that the file is back, and that the change is gone.
6. It checks that search finds a test document before the backup, after the restore, and after an indexer restart.
7. It resets the admin's password with `reset-password.sh` and checks the new and the old password.

The test takes about 1 minute after the images are downloaded (about 1.9 GB).

## Decisions

All 8 official defaults have been decided:

1. ~~The port is published on every network interface, with no HTTPS.~~ It is now published on `127.0.0.1`, behind the Cloudflare Tunnel.
2. ~~The image tag `stable` changes with each pull, and `redis` has no fixed version.~~ AFFiNE is fixed at `0.27.4` and Redis at `8`. Upgrades follow "Upgrade".
3. ~~The database accepts connections without a password.~~ It needs `POSTGRES_PASSWORD` (scram-sha-256).
4. Uploaded files stay on the local disk (decided). The nightly archive holds them. S3 storage would make every upload depend on the internet link. Look at it again if AFFiNE gets a standby server.
5. No email server (decided: one user). Invite links still work. To reset a password, see "Forgot your password".
6. The AI assistant stays on, with your own key from a cloud provider (decided). Add the key in the app: **Workspace Settings → Integrations → AI BYOK**. Only the text that you give to the AI goes to that provider. `allowCustomEndpoint` is off, because no custom model server is in use. AFFiNE encrypts the key with `config/private.key`. The backup archive holds that file, and `restore.sh` puts it back, so the key works after a restore.
7. The search indexer is on (decided). It gives server-side search and keyword search for the AI. `restore.sh` starts the rebuild of the index.
8. Sign-up is off (decided: one user). A new email address gets `SIGN_UP_FORBIDDEN`. To add a person later, set `allowSignup` to `true` at `/admin/settings`, or create the account there.

The off-site copy of the backups to the cloud server is in `../offsite/`. See `../offsite/README.md`.
