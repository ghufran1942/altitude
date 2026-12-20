# Off-site copy of the backups

The main server writes the backups of Altitude (`deploy/backups/`) and AFFiNE (`affine/backups/`). This folder copies them to the cloud server, so a lost or damaged main server does not take the backups with it.

| Server | File | What it does |
|---|---|---|
| Cloud | `pull.yml` | Every `PULL_EVERY_HOURS` (6), pulls new files, checks each one, keeps them `PULL_KEEP_DAYS` (60) days |
| Main | `serve.yml` | Gives the cloud server read-only access to the two backup folders over SSH |

The cloud server pulls, so the main server holds no key to the cloud server. An attacker on the main server cannot delete the off-site copies.

The access is narrow:

- `serve` accepts one key only: the one that the cloud server made.
- That key can only run `rsync` in read mode, inside the backup folders (`rrsync -ro`). It cannot open a shell, forward ports or write. The folders are also mounted read-only.
- `serve` listens on the private tunnel address only (the same tunnel as the database replication, for example Tailscale). Never on a public address.

Each copied file is checked once: `pg_restore --list` for a dump, `gzip -t` and `tar -t` for a file archive. A damaged file is renamed to `<name>.bad` and reported as `FAIL` in the log. The copy is never deleted because the main server deleted its file: only `PULL_KEEP_DAYS` deletes copies.

Altitude's standby on the cloud server also writes its own dumps from its replica. The copy adds the main server's own dumps, and the only off-site copy of AFFiNE.

## Setup (once)

Do this when the cloud server is ready and the tunnel between the servers works (see "Set up the tunnel" in `deploy/README.md`).

1. On the cloud server, in the repository:
   ```bash
   cp offsite/.env.example offsite/.env && chmod 600 offsite/.env
   mkdir -p offsite/copies
   ```
   In `offsite/.env`, set `MAIN_HOST` to the main server's tunnel address (`tailscale ip -4` on the main server).
2. Start the pull side and read its public key:
   ```bash
   docker compose -f offsite/pull.yml up -d --build
   docker compose -f offsite/pull.yml logs pull | grep ssh-ed25519
   ```
   The first runs fail until step 4 is done. That is expected.
3. On the main server:
   ```bash
   cp offsite/.env.example offsite/.env && chmod 600 offsite/.env
   ```
   In `offsite/.env`, set:
   - `PULL_PUBLIC_KEY`: the whole line from step 2 that starts with `ssh-ed25519`.
   - `OFFSITE_LISTEN_ADDR`: the main server's own tunnel address.
   - `ALTITUDE_BACKUP_DIR` and `AFFINE_BACKUP_DIR`, only if you changed `BACKUP_DIR` in `deploy/.env` or `affine/.env`. The paths are relative to `offsite/`.
4. Start the serve side:
   ```bash
   docker compose -f offsite/serve.yml up -d --build --wait
   ```
5. On the cloud server, start a run now instead of waiting for the next one, and check the copy:
   ```bash
   docker compose -f offsite/pull.yml restart pull
   docker compose -f offsite/pull.yml logs --tail 20 pull   # "copied and checked ..." and "done"
   ls offsite/copies/altitude offsite/copies/affine
   ```

The first connection stores the main server's SSH host key in `offsite/data/pull/known_hosts`. The serve side keeps its host key in `offsite/data/serve/`, so it stays the same after a restart or an upgrade.

## Check it

- `docker compose -f offsite/pull.yml ps` shows `healthy` when a full run worked in the last two intervals (13 hours with the default of 6).
- `docker compose -f offsite/pull.yml logs pull | grep FAIL` lists failed runs and damaged files.

## Restore from the copy

The copies are the same files that the main server wrote. Copy the ones you need back to the main server, then follow "Restore" in `affine/README.md`, or "Backups" in `deploy/README.md`.

## Failover

After `deploy/promote.sh`, the main server is down, so the pull side fails and becomes `unhealthy`. Stop it on the cloud server: `docker compose -f offsite/pull.yml stop`. When you set up the old main server again as the standby ("Failback" in `deploy/README.md`), you can run the two sides the other way round.

## Test

```bash
offsite/test.sh
```

It runs both sides on one machine, in Docker, with a real `pg_dump` file. It checks the copy, the file checks, the read-only access, a damaged file and the retention. It takes about one minute and does not touch real backups.
