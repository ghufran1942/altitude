# backend

The Altitude API, in Rust: Axum, Tokio and sqlx on PostgreSQL 16.
It replaces the direct Supabase calls of v1.

## Run

```bash
sandbox/run.sh                      # local PostgreSQL in Docker
cd backend
DATABASE_URL=postgres://altitude:altitude@localhost:55432/altitude \
JWT_SECRET=$(openssl rand -hex 32) ALLOW_SIGNUP=true \
cargo run
```

## Commands

| Command | What it does |
| --- | --- |
| `altitude-backend serve` | Apply migrations, then serve the API. The default command. |
| `altitude-backend migrate` | Apply migrations and exit. |
| `altitude-backend import-supabase --from <url>` | Copy users and data from a v1 Supabase project. See below. |
| `altitude-backend create-user --email <email>` | Create a user, or set a new password. The password comes from `ALTITUDE_PASSWORD` or stdin. |
| `altitude-backend healthcheck` | Exit 0 if the local server answers `/healthz`. The container health check uses it. |

On a read-only standby, the backend does not apply migrations. Writes return 503.

## Environment

| Variable | Default | Use |
| --- | --- | --- |
| `DATABASE_URL` | required | The v2 database. |
| `JWT_SECRET` | required for `serve` | Key for access tokens. At least 32 bytes. The main and backup servers must use the same key. |
| `BIND` | `0.0.0.0:8080` | Listen address. |
| `ACCESS_TTL_SECS` | `900` | Access token lifetime. |
| `REFRESH_TTL_DAYS` | `30` | Refresh token lifetime: how long a device stays signed in. |
| `ALLOW_SIGNUP` | `false` | Allow `POST /api/auth/signup`. |
| `CORS_ORIGINS` | empty | Origins for the native apps, for example `capacitor://localhost,http://localhost`. |
| `RUST_LOG` | `altitude_backend=info,tower_http=info` | Log filter. |

## API

All paths start with `/api`. Send `Authorization: Bearer <access_token>` on every call except the four auth calls. Errors are `{"error": "..."}`.

| Method and path | Body | Result |
| --- | --- | --- |
| `POST /auth/signup` | `{email, password}` | 201, session |
| `POST /auth/login` | `{email, password}` | session; 401 if wrong |
| `POST /auth/refresh` | `{refresh_token}` | new session; the old refresh token stops working |
| `POST /auth/logout` | `{refresh_token}` | 204 |
| `GET /auth/me` | | `{id, email, created_at}` |
| `GET /state` | | `{data, writer_id, updated_at}`; `data` is null if never saved |
| `PUT /state` | `{data, writer_id}` | `{updated_at}`; last write wins |
| `GET /state/ws` | WebSocket | see below |
| `GET, POST /accounts` | `{name, kind?, on_budget?, archived?, sort_order?}` | rows; 201, row |
| `PATCH /accounts/{id}` | any account fields | row |
| `DELETE /accounts/{id}/transactions` | | `{deleted}` |
| `GET, POST /envelopes` | `{name, icon?, kind?, linked_account_id?, sort_order?, archived?, limit_cents?}` | rows; 201, row |
| `PATCH /envelopes/{id}` | any envelope fields; `null` clears `icon`, `linked_account_id`, `limit_cents` | row |
| `GET /transactions?month=YYYY-MM` | | rows of that month, newest first |
| `GET /transactions?kind=starting` | | starting-balance rows |
| `GET /transactions?account_id=&through=YYYY-MM-DD` | | rows that move the account up to the date, both transfer ends |
| `POST /transactions` | `{account_id, date, amount_cents, payee?, note?, envelope_id?, transfer_account_id?, kind?, cleared?, import_hash?}` | 201, row |
| `PATCH /transactions/{id}` | any transaction fields; `null` clears the nullable ones | row |
| `DELETE /transactions/{id}` | | 204 |
| `POST /transactions/import` | `{rows: [...]}`, at most 1000 | `{inserted, skipped}`; all or nothing |
| `POST /transactions/existing-hashes` | `{hashes: [...]}` | `{hashes: [found]}` |
| `GET /budget/monthly-totals` | | `[{envelope_id, month, total_cents}]` |
| `GET /budget/account-totals` | | `[{account_id, total_cents}]` |
| `GET, PUT /paycheck` | `{payee?, start_date?, pay_days?, splits?}` | row or null; row |

A session is `{access_token, token_type: "Bearer", expires_in, refresh_token, user}`.

Outside `/api`: `GET /healthz` (process up) and `GET /readyz` (`{"db": "ok", "role": "primary" | "standby"}`).

### Live sync over WebSocket

1. Open `/api/state/ws` and send `{"type": "auth", "token": "<access_token>"}` within 10 seconds.
2. The server sends `{"type": "ready"}`.
3. After each write to your workspace, from any device and any backend instance, the server sends `{"type": "state", "data", "writer_id", "updated_at"}`. Ignore messages that have your own `writer_id`.
4. When the access token expires, the server sends `{"type": "expired"}` and closes the socket. Refresh the token and connect again.

## Migrate data from Supabase (v1)

1. In Supabase, open **Project Settings → Database** and copy the connection string (direct connection, port 5432).
2. Run the import against the v2 database:
   ```bash
   DATABASE_URL=<v2 database> altitude-backend import-supabase --from '<supabase connection string>'
   ```
3. Check the report. It lists the rows read and inserted per table.

What the import does:

- It copies `auth.users` and the tables `app_state`, `accounts`, `envelopes`, `transactions`, `allocations` and `paychecks`. User ids do not change.
- Users keep their passwords. The bcrypt hash moves as it is, and the backend re-hashes it with argon2id at the user's next sign-in.
- A user without a password, such as an OAuth user, cannot sign in. Set a password with `create-user`.
- Everything is copied in one transaction. Rows that already exist are skipped, so you can run the import again.
- Supabase is only read.

Make sure the v2 database has no user with the same email and a different id. If it has one, the import stops and copies nothing.

## Tests

```bash
sandbox/run.sh && cd backend && cargo test
```

Each integration test creates its own database in the sandbox. Set `TEST_DATABASE_URL` and `TEST_SUPERUSER_URL` to use another server.
