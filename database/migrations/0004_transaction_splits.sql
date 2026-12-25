-- Split transactions: the parts of a transaction (D-14).

-- transaction_splits refers to transactions by (id, user_id).
alter table transactions
  add constraint transactions_id_user_key unique (id, user_id);

-- ============================================================
-- transaction_splits: one row per part. The parent transaction keeps its
-- amount and account.
-- transfer_account_id set = the part is a transfer to that account.
-- amount_cents is signed: negative is an outflow.
-- ============================================================
create table transaction_splits (
  id                   uuid primary key default gen_random_uuid(),
  user_id              uuid not null references users (id) on delete cascade,
  transaction_id       uuid not null,
  amount_cents         bigint not null,
  envelope_id          uuid,
  transfer_account_id  uuid,
  payee                text,
  note                 text,
  sort_order           int not null default 0,
  created_at           timestamptz not null default now(),
  foreign key (transaction_id, user_id)
    references transactions (id, user_id) on delete cascade,
  -- Deleting an envelope keeps its parts: only envelope_id is cleared.
  foreign key (envelope_id, user_id)
    references envelopes (id, user_id) on delete set null (envelope_id),
  foreign key (transfer_account_id, user_id)
    references accounts (id, user_id) on delete cascade
);
create index transaction_splits_user_tx_idx on transaction_splits (user_id, transaction_id);
