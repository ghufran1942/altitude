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

-- ============================================================
-- aggregates: the functions of 0001, with split parts counted. For
-- transactions without parts, both return the same rows as before.
-- ============================================================

-- A transaction with parts counts by its parts, under the envelope of each
-- part and the month of the parent. A part that is a transfer is neither
-- income nor spending, so it is left out.
create or replace function budget_monthly_totals(p_user uuid)
returns table (envelope_id uuid, month text, total_cents bigint)
language sql stable as $$
  select s.envelope_id,
         to_char(s.date, 'YYYY-MM') as month,
         sum(s.amount_cents)::bigint as total_cents
  from (
    select t.envelope_id, t.date, t.amount_cents
    from transactions t
    where t.user_id = p_user
      and t.kind = 'normal'
      and not exists (
        select 1 from transaction_splits p
        where p.user_id = p_user
          and p.transaction_id = t.id
      )
    union all
    select p.envelope_id, t.date, p.amount_cents
    from transaction_splits p
    join transactions t on t.id = p.transaction_id and t.user_id = p.user_id
    where p.user_id = p_user
      and t.kind = 'normal'
      and p.transfer_account_id is null
  ) s
  group by s.envelope_id, to_char(s.date, 'YYYY-MM');
$$;

-- The parent amount counts on the parent account. A transfer, as a whole
-- transaction or as one part, also counts on the receiving account.
create or replace function budget_account_totals(p_user uuid)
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
    union all
    select p.transfer_account_id as acct, -p.amount_cents as delta
    from transaction_splits p
    where p.user_id = p_user
      and p.transfer_account_id is not null
  ) s
  group by s.acct;
$$;
