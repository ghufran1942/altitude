-- YNAB sync: links between YNAB ids and Altitude rows, payee names, and the
-- per-user sync state (D-2, D-3, D-4).
--
-- ynab_links has no foreign key on altitude_id: one table holds links to
-- several Altitude tables (D-2). The sync engine deletes a link together with
-- the row it names.

-- ============================================================
-- ynab_links: (user_id, kind, ynab_id) -> altitude_id.
-- payee_ynab_id is set only for transaction and subtransaction links.
-- ============================================================
create table ynab_links (
  user_id        uuid not null references users (id) on delete cascade,
  kind           text not null check (kind in ('account', 'category_group', 'category', 'transaction', 'subtransaction')),
  ynab_id        text not null,
  altitude_id    uuid not null,
  payee_ynab_id  text,
  primary key (user_id, kind, ynab_id)
);
create index ynab_links_altitude_idx on ynab_links (user_id, altitude_id);

-- ============================================================
-- ynab_payees: payee names by YNAB payee id (D-3).
-- ============================================================
create table ynab_payees (
  user_id  uuid not null references users (id) on delete cascade,
  ynab_id  text not null,
  name     text not null,
  primary key (user_id, ynab_id)
);

-- ============================================================
-- ynab_sync_state: one row per user (D-4). server_knowledge is null until
-- the first sync commits. last_status is null until the first run ends.
-- ============================================================
create table ynab_sync_state (
  user_id           uuid primary key references users (id) on delete cascade,
  plan_id           text,
  plan_name         text,
  server_knowledge  bigint,
  last_started_at   timestamptz,
  last_finished_at  timestamptz,
  last_status       text check (last_status in ('ok', 'error')),
  last_error        text,
  last_report       jsonb,
  updated_at        timestamptz not null default now()
);
