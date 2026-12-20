-- Altitude v2 schema for plain PostgreSQL 16+.
--
-- Ported from database/legacy-supabase/. What changed against v1:
--   * auth.users (Supabase) is replaced by public.users. User ids stay the
--     same uuids, so the Supabase data migration keeps every foreign key.
--   * Row level security is gone. The backend is the only client and checks
--     ownership on every query. As a second line, every reference between
--     user-owned rows is a composite foreign key on (id, user_id), so a row
--     can never point at a row owned by another user.
--   * The supabase_realtime publication is replaced by a NOTIFY trigger on
--     app_state. Every backend instance LISTENs and pushes the change to the
--     user's other devices over WebSocket.
--
-- The backend applies the files in this folder with sqlx::migrate! at start.

create extension if not exists citext;

-- ============================================================
-- users and sessions
-- password_hash is a PHC string. New accounts use argon2id. Accounts
-- migrated from Supabase keep their bcrypt hash ($2a$...) until the next
-- sign-in, when the backend re-hashes the password with argon2id.
-- ============================================================
create table users (
  id             uuid primary key default gen_random_uuid(),
  email          citext not null unique,
  password_hash  text not null,
  created_at     timestamptz not null default now(),
  updated_at     timestamptz not null default now()
);

-- One row per signed-in device. The client holds the refresh token; the
-- database holds only its SHA-256 hash.
create table sessions (
  id                  uuid primary key default gen_random_uuid(),
  user_id             uuid not null references users (id) on delete cascade,
  refresh_token_hash  bytea not null unique,
  user_agent          text,
  created_at          timestamptz not null default now(),
  last_used_at        timestamptz not null default now(),
  expires_at          timestamptz not null
);
create index sessions_user_idx on sessions (user_id);
create index sessions_expires_idx on sessions (expires_at);

-- ============================================================
-- app_state: one row per user holding the whole workspace as JSON.
-- Last write wins. writer_id names the device that wrote last, so that
-- device can ignore the echo of its own change.
-- ============================================================
create table app_state (
  user_id     uuid primary key references users (id) on delete cascade,
  data        jsonb not null default '{}'::jsonb,
  writer_id   text,
  updated_at  timestamptz not null default now()
);

create function app_state_notify() returns trigger
language plpgsql as $$
begin
  -- The payload stays small (NOTIFY payloads are limited to 8000 bytes).
  -- Listeners load the row itself.
  perform pg_notify(
    'app_state',
    json_build_object('user_id', new.user_id, 'writer_id', new.writer_id)::text
  );
  return new;
end $$;

create trigger app_state_notify
  after insert or update on app_state
  for each row execute function app_state_notify();

-- ============================================================
-- accounts
-- ============================================================
create table accounts (
  id          uuid primary key default gen_random_uuid(),
  user_id     uuid not null references users (id) on delete cascade,
  name        text not null,
  kind        text not null default 'checking'
              check (kind in ('checking', 'savings', 'cash', 'credit')),
  on_budget   boolean not null default true,
  archived    boolean not null default false,
  sort_order  int not null default 0,
  created_at  timestamptz not null default now(),
  unique (id, user_id)
);

-- ============================================================
-- envelopes
-- kind = 'payment' rows belong to a credit account (phase 2).
-- ============================================================
create table envelopes (
  id                 uuid primary key default gen_random_uuid(),
  user_id            uuid not null references users (id) on delete cascade,
  name               text not null,
  icon               text,
  kind               text not null default 'normal'
                     check (kind in ('normal', 'payment')),
  linked_account_id  uuid,
  sort_order         int not null default 0,
  archived           boolean not null default false,
  limit_cents        bigint,                      -- null = no limit set
  created_at         timestamptz not null default now(),
  unique (id, user_id),
  foreign key (linked_account_id, user_id)
    references accounts (id, user_id) on delete cascade
);

-- ============================================================
-- transactions
--   normal   — real income or spending
--   transfer — between own accounts; neither income nor expense
--   starting — pre-existing balance, predates budgeting
-- amount_cents is signed: negative is an outflow.
-- ============================================================
create table transactions (
  id                   uuid primary key default gen_random_uuid(),
  user_id              uuid not null references users (id) on delete cascade,
  account_id           uuid not null,
  date                 date not null,
  amount_cents         bigint not null,
  payee                text,
  note                 text,
  envelope_id          uuid,
  transfer_account_id  uuid,
  kind                 text not null default 'normal'
                       check (kind in ('normal', 'transfer', 'starting')),
  cleared              boolean not null default false,
  import_hash          text,
  created_at           timestamptz not null default now(),
  foreign key (account_id, user_id)
    references accounts (id, user_id) on delete cascade,
  -- Deleting an envelope keeps its transactions: only envelope_id is cleared.
  foreign key (envelope_id, user_id)
    references envelopes (id, user_id) on delete set null (envelope_id),
  foreign key (transfer_account_id, user_id)
    references accounts (id, user_id) on delete cascade
);

create index transactions_user_date_idx     on transactions (user_id, date desc);
create index transactions_user_envelope_idx on transactions (user_id, envelope_id);
create index transactions_user_account_idx  on transactions (user_id, account_id);

-- Makes re-importing an overlapping bank export safe. Not partial, so that
-- "on conflict (user_id, import_hash)" can use it. NULLs are distinct, so
-- hand-entered rows (import_hash is null) are not constrained.
create unique index transactions_user_import_hash_uniq
  on transactions (user_id, import_hash);

-- ============================================================
-- allocations (unused in phase 1)
-- ============================================================
create table allocations (
  id            uuid primary key default gen_random_uuid(),
  user_id       uuid not null references users (id) on delete cascade,
  month         text not null check (month ~ '^\d{4}-\d{2}$'),   -- 'YYYY-MM'
  envelope_id   uuid not null,
  amount_cents  bigint not null,
  created_at    timestamptz not null default now(),
  unique (user_id, month, envelope_id),
  foreign key (envelope_id, user_id)
    references envelopes (id, user_id) on delete cascade
);

-- ============================================================
-- paychecks: one recurring income template per user.
--   pay_days [{ "day": 15, "amount_cents": 240000 }, ...]
--   splits   [{ "account_id": "<uuid>", "percent": 60 }, ...]
-- ============================================================
create table paychecks (
  id          uuid primary key default gen_random_uuid(),
  user_id     uuid not null unique references users (id) on delete cascade,
  payee       text not null default 'Paycheck',
  start_date  date,                              -- never back-fill before this
  pay_days    jsonb not null default '[]'::jsonb,
  splits      jsonb not null default '[]'::jsonb,
  created_at  timestamptz not null default now()
);

-- ============================================================
-- aggregates: compact summaries, so the client never loads the whole ledger.
-- ============================================================
create function budget_monthly_totals(p_user uuid)
returns table (envelope_id uuid, month text, total_cents bigint)
language sql stable as $$
  select t.envelope_id,
         to_char(t.date, 'YYYY-MM') as month,
         sum(t.amount_cents)::bigint as total_cents
  from transactions t
  where t.user_id = p_user
    and t.kind = 'normal'
  group by t.envelope_id, to_char(t.date, 'YYYY-MM');
$$;

-- A transfer is one row on the account the money left. The receiving account
-- appears only as transfer_account_id, so both ends are counted here.
create function budget_account_totals(p_user uuid)
returns table (account_id uuid, total_cents bigint)
language sql stable as $$
  select s.acct as account_id, sum(s.delta)::bigint as total_cents
  from (
    select t.account_id as acct, t.amount_cents as delta
    from transactions t
    where t.user_id = p_user
    union all
    select t.transfer_account_id as acct, -t.amount_cents as delta
    from transactions t
    where t.user_id = p_user
      and t.kind = 'transfer'
      and t.transfer_account_id is not null
  ) s
  group by s.acct;
$$;
