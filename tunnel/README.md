# Cloudflare Tunnel

One `cloudflared` container gives both sites public HTTPS addresses:

| Address | Goes to | Stack |
|---|---|---|
| `https://altitude.<your-domain>` | `http://localhost:8080` | `deploy/compose.yml` (Altitude) |
| `https://notes.<your-domain>` | `http://localhost:3010` | `affine/compose.yml` (AFFiNE) |

The connector connects out to Cloudflare, so no port opens on your router and your home IP address stays hidden.
Cloudflare provides the certificates and passes WebSockets through, which live sync needs.
Both stacks publish their ports on `127.0.0.1` only, so only this server can reach them.

Requirements:

- The domain's DNS is managed by Cloudflare.
- The server runs Linux. The connector uses host networking.

## Setup (once)

1. In the Cloudflare dashboard, open **Zero Trust → Networks → Tunnels → Create a tunnel**. Choose **Cloudflared** and name it, for example `home`.
2. Copy the token from the install command (the long value after `--token`) into `tunnel/.env`. Keep `COMPOSE_PROFILES=tunnel` from the example:
   ```bash
   cp tunnel/.env.example tunnel/.env
   chmod 600 tunnel/.env      # then paste the token after TUNNEL_TOKEN=
   ```
3. In the tunnel, add two **public hostnames**:
   - Subdomain `altitude`, your domain, service type `HTTP`, URL `localhost:8080`.
   - Subdomain `notes`, your domain, service type `HTTP`, URL `localhost:3010`.

   Cloudflare creates the DNS records.
4. Check the published addresses of the stacks. Both defaults are `127.0.0.1`:
   - In `deploy/.env`, `HTTP_PUBLISH_ADDR=127.0.0.1`.
   - In `affine/.env`, `AFFINE_PUBLISH_ADDR=127.0.0.1`.
5. In `affine/config/config.json`, set `"externalUrl": "https://notes.<your-domain>"`. Then restart AFFiNE: `docker compose -f affine/compose.yml up -d`.
6. Turn the tunnel on for the root `compose.yml`, then start it:
   ```bash
   cp .env.example .env      # COMPOSE_PROFILES=tunnel
   docker compose up -d
   docker compose logs cloudflared --tail 20   # look for "Registered tunnel connection"
   ```
   The connector starts only with the `tunnel` profile. `./.env` turns it on for the root `compose.yml`, and `tunnel/.env` turns it on for `docker compose -f tunnel/compose.yml` on its own (as in "Failover").
7. Check both sites:
   - `https://altitude.<your-domain>/readyz` must return `"role": "primary"`.
   - `https://notes.<your-domain>/` must open the AFFiNE sign-in page.

For the native Altitude apps, set `VITE_API_URL=https://altitude.<your-domain>` when you build them.

## Failover to the cloud server

Each tunnel has one token. If a connector with that token runs on two servers, Cloudflare splits the traffic between them, so a standby would get requests it cannot serve.

- **Normal operation:** the connector runs on the main server only. The cloud server keeps `tunnel/.env` with the same token, but does not run the connector.
- **Failover:**
  1. Promote the standby: `deploy/promote.sh`.
  2. On the cloud server, start the connector: `docker compose -f tunnel/compose.yml up -d`.
  3. If the main server can still be reached, stop its connector: `docker compose -f tunnel/compose.yml down`.

  You do not need to change DNS.

The AFFiNE stack has no standby on the cloud server yet. Until it has one, `notes.` returns an error during a failover.
