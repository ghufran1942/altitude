-- Schema tests for migration 0004_transaction_splits.sql (R-003, R-007 to R-013; D-14, ST-24).
-- Two transactions, each rolled back. A failed assertion raises, so psql exits non-zero.
begin;
-- D-14: columns, types, nullability and defaults.
do $$
declare got text; want text;
begin
  select string_agg(concat_ws(':', column_name, data_type, is_nullable, column_default), ', ' order by column_name)
    into got from information_schema.columns where table_name = 'transaction_splits';
  want := 'amount_cents:bigint:NO, created_at:timestamp with time zone:NO:now(), envelope_id:uuid:YES, '
       || 'id:uuid:NO:gen_random_uuid(), note:text:YES, payee:text:YES, sort_order:integer:NO:0, '
       || 'transaction_id:uuid:NO, transfer_account_id:uuid:YES, user_id:uuid:NO';
  if got is distinct from want then raise exception 'FAIL D-14: columns are %', got; end if;
end $$;
-- D-14, ST-24: keys and delete actions; the unique key of transactions; the index.
-- R-003: the user_id cascade is hidden by the other cascades, so it is pinned here.
do $$
declare got text; want text;
begin
  select string_agg(pg_get_constraintdef(oid), '; ' order by pg_get_constraintdef(oid) collate "C")
    into got from pg_constraint
    where conrelid = to_regclass('transaction_splits') or conname = 'transactions_id_user_key';
  want := 'FOREIGN KEY (envelope_id, user_id) REFERENCES envelopes(id, user_id) ON DELETE SET NULL (envelope_id); '
       || 'FOREIGN KEY (transaction_id, user_id) REFERENCES transactions(id, user_id) ON DELETE CASCADE; '
       || 'FOREIGN KEY (transfer_account_id, user_id) REFERENCES accounts(id, user_id) ON DELETE CASCADE; '
       || 'FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE; '
       || 'PRIMARY KEY (id); UNIQUE (id, user_id)';
  if got is distinct from want then raise exception 'FAIL D-14: constraints are %', got; end if;
  select indexdef into got from pg_indexes where indexname = 'transaction_splits_user_tx_idx';
  if got is null or got not like '% ON public.transaction_splits USING btree (user_id, transaction_id)' then
    raise exception 'FAIL D-14: index is %', got;
  end if;
end $$;
-- Ids: the first digit is the owner (a or b). Accounts c*, envelopes e*, transactions f*, parts d*.
insert into users (id, email, password_hash)
select (o || '0000000-0000-0000-0000-000000000000')::uuid, o || '-split@example.com', 'x' from unnest(array['a','b']) o;
insert into accounts (id, user_id, name)
select (o || '0000000-0000-0000-0000-0000000000c' || n)::uuid, (o || '0000000-0000-0000-0000-000000000000')::uuid, 'acct'
from unnest(array['a','b']) o, unnest(array[1,2]) n;
insert into envelopes (id, user_id, name)
select (o || '0000000-0000-0000-0000-0000000000e' || n)::uuid, (o || '0000000-0000-0000-0000-000000000000')::uuid, 'env'
from unnest(array['a','b']) o, unnest(array[1,2]) n;
insert into transactions (id, user_id, account_id, date, amount_cents)
select (o || '0000000-0000-0000-0000-0000000000f' || n)::uuid, (o || '0000000-0000-0000-0000-000000000000')::uuid,
       (o || '0000000-0000-0000-0000-0000000000c1')::uuid, '2026-03-10', -10000
from unnest(array['a','b']) o, unnest(array[1,2]) n;
-- Per user: d1 and d2 on transaction f1 (d2 is a transfer to c2), d3 on f2.
insert into transaction_splits (id, user_id, transaction_id, amount_cents, envelope_id, transfer_account_id)
select (o || '0000000-0000-0000-0000-0000000000d' || n)::uuid, (o || '0000000-0000-0000-0000-000000000000')::uuid,
       (o || '0000000-0000-0000-0000-0000000000f' || f)::uuid, amt,
       (o || '0000000-0000-0000-0000-0000000000' || env)::uuid, (o || '0000000-0000-0000-0000-0000000000' || xfer)::uuid
from unnest(array['a','b']) o,
     (values (1, 1, -7000, 'e1', null), (2, 1, -3000, null, 'c2'), (3, 2, -10000, 'e2', null)) p(n, f, amt, env, xfer);

-- R-007: neither user may reference the other's transaction, envelope or account, on insert or update.
do $$
declare me text; other text; col text; ref text; own text; stmt text;
begin
  foreach me in array array['a','b'] loop
    other := case me when 'a' then 'b' else 'a' end;
    foreach col in array array['transaction_id:f1', 'envelope_id:e1', 'transfer_account_id:c1'] loop
      ref := other || '0000000-0000-0000-0000-0000000000' || split_part(col, ':', 2);
      own := me || '0000000-0000-0000-0000-0000000000';
      col := split_part(col, ':', 1);
      foreach stmt in array array[
        format('update transaction_splits set %I = %L where id = %L', col, ref, own || 'd3'),
        case when col = 'transaction_id' then
          format('insert into transaction_splits (user_id, transaction_id, amount_cents) values (%L, %L, -1)',
                 me || '0000000-0000-0000-0000-000000000000', ref)
        else
          format('insert into transaction_splits (user_id, transaction_id, amount_cents, %I) values (%L, %L, -1, %L)',
                 col, me || '0000000-0000-0000-0000-000000000000', own || 'f1', ref)
        end]
      loop
        begin
          execute stmt;
          raise exception 'FAIL R-007: accepted: %', stmt;
        exception when foreign_key_violation then null;
        end;
      end loop;
    end loop;
  end loop;
end $$;

-- "part:envelope:transfer:amount" of every part, by id; ids cut to owner + suffix.
create function pg_temp.parts() returns text language sql as $$
  select string_agg(concat_ws(':', left(id::text, 1) || right(id::text, 2), coalesce(right(envelope_id::text, 2), '-'),
                    coalesce(right(transfer_account_id::text, 2), '-'), amount_cents), ' ' order by id)
  from transaction_splits $$;

-- R-009: deleting envelope e1 of A keeps the part that used it, with no envelope.
delete from envelopes where id = 'a0000000-0000-0000-0000-0000000000e1';
do $$ begin
  if pg_temp.parts() is distinct from
     'ad1:-:-:-7000 ad2:-:c2:-3000 ad3:e2:-:-10000 bd1:e1:-:-7000 bd2:-:c2:-3000 bd3:e2:-:-10000' then
    raise exception 'FAIL R-009: parts are %', pg_temp.parts();
  end if;
end $$;

-- R-008: deleting transaction f1 of A deletes its two parts and no other.
delete from transactions where id = 'a0000000-0000-0000-0000-0000000000f1';
do $$ begin
  if pg_temp.parts() is distinct from 'ad3:e2:-:-10000 bd1:e1:-:-7000 bd2:-:c2:-3000 bd3:e2:-:-10000' then
    raise exception 'FAIL R-008: parts are %', pg_temp.parts();
  end if;
end $$;

-- D-14: deleting the target account of a transfer part deletes that part; its parent stays.
delete from accounts where id = 'b0000000-0000-0000-0000-0000000000c2';
do $$ begin
  if pg_temp.parts() is distinct from 'ad3:e2:-:-10000 bd1:e1:-:-7000 bd3:e2:-:-10000'
     or not exists (select 1 from transactions where id = 'b0000000-0000-0000-0000-0000000000f1') then
    raise exception 'FAIL D-14: after account delete, parts are %', pg_temp.parts();
  end if;
end $$;

-- R-003: deleting user A empties A in all five tables and leaves the rows of user B unchanged.
insert into ynab_links (user_id, kind, ynab_id, altitude_id)
select id, 'account', 'y', gen_random_uuid() from users where email like '_-split@%';
insert into ynab_payees (user_id, ynab_id, name) select id, 'p', 'Shop' from users where email like '_-split@%';
insert into ynab_sync_state (user_id) select id from users where email like '_-split@%';
insert into category_groups (user_id, name) select id, 'G' from users where email like '_-split@%';
create temp view owned as
  select 'ynab_links' t, user_id, to_jsonb(x)::text r from ynab_links x
  union all select 'ynab_payees', user_id, to_jsonb(x)::text from ynab_payees x
  union all select 'ynab_sync_state', user_id, to_jsonb(x)::text from ynab_sync_state x
  union all select 'category_groups', user_id, to_jsonb(x)::text from category_groups x
  union all select 'transaction_splits', user_id, to_jsonb(x)::text from transaction_splits x;
create temp table before as select * from owned;
delete from users where id = 'a0000000-0000-0000-0000-000000000000';
do $$
declare got text;
begin
  select string_agg(distinct t, ' ') into got from before where user_id = 'a0000000-0000-0000-0000-000000000000';
  if got is distinct from 'category_groups transaction_splits ynab_links ynab_payees ynab_sync_state' then
    raise exception 'FAIL R-003: user A had rows only in %', got;
  end if;
  if exists (select 1 from owned where user_id = 'a0000000-0000-0000-0000-000000000000') then
    raise exception 'FAIL R-003: rows of user A remain';
  end if;
  if exists ((select * from before where user_id = 'b0000000-0000-0000-0000-000000000000'
              except all select * from owned)
             union all (select * from owned where user_id = 'b0000000-0000-0000-0000-000000000000'
              except all select * from before)) then
    raise exception 'FAIL R-003: rows of user B changed';
  end if;
end $$;

rollback;

-- Budget totals with split parts (R-010 to R-013; D-14). Own data.
begin;
-- pg_temp.id('a', 'c1') is account c1 of user a. Accounts c*, envelopes e*, transactions f*.
create function pg_temp.id(o text, s text) returns uuid language sql as $$
  select (o || '0000000-0000-0000-0000-0000000000' || s)::uuid $$;
insert into users (id, email, password_hash)
select pg_temp.id(o, '00'), o || '-totals@example.com', 'x' from unnest(array['a','b','c','d','e']) o;
insert into accounts (id, user_id, name)
select pg_temp.id(o, c), pg_temp.id(o, '00'), c from unnest(array['a','b','c','d','e']) o, unnest(array['c1','c2']) c;
insert into envelopes (id, user_id, name)
select pg_temp.id(o, e), pg_temp.id(o, '00'), e from unnest(array['a','b','c','d']) o, unnest(array['e1','e2']) e;
-- a: the R-010 data. b: the R-011 and R-013 data. c: the other cases. d: the rows of schema_test.sql
-- (no parts), plus two rows that sum to zero. e: no transactions.
insert into transactions (id, user_id, account_id, date, amount_cents, kind, envelope_id, transfer_account_id)
select pg_temp.id(o, f), pg_temp.id(o, '00'), pg_temp.id(o, acct), day::date, amt, kind,
       case when env is not null then pg_temp.id(o, env) end,
       case when xfer is not null then pg_temp.id(o, xfer) end
from (values
  ('a', 'f1', 'c1', '2026-03-10', -10000, 'normal',   null, null),
  ('a', 'f2', 'c1', '2026-03-11',   -500, 'normal',   'e1', null),
  ('b', 'f1', 'c1', '2026-03-10', -10000, 'normal',   null, null),
  ('c', 'f1', 'c1', '2025-11-30',  -8000, 'normal',   'e1', null),
  ('c', 'f2', 'c1', '2025-11-15',   -400, 'normal',   null, null),
  ('c', 'f3', 'c1', '2025-12-01',   -900, 'normal',   'e1', null),
  ('c', 'f4', 'c1', '2025-12-02',   -600, 'normal',   'e2', null),
  ('c', 'f5', 'c1', '2025-12-03',  -5000, 'transfer', null, 'c2'),
  ('c', 'f6', 'c1', '2025-12-04',   -700, 'transfer', null, 'c2'),
  ('c', 'f7', 'c1', '2025-12-05',  -1300, 'starting', null, null),
  ('c', 'f8', 'c1', '2025-12-06',   -500, 'normal',   'e1', null),
  ('d', 'f1', 'c1', '2026-01-01',   5000, 'normal',   null, null),
  ('d', 'f2', 'c1', '2026-01-05',  -1200, 'normal',   'e1', null),
  ('d', 'f3', 'c1', '2026-02-03',   -800, 'normal',   'e1', null),
  ('d', 'f4', 'c1', '2026-01-10',   -300, 'transfer', null, 'c2'),
  ('d', 'f5', 'c2', '2025-12-31',  -2000, 'starting', null, null),
  ('d', 'f6', 'c1', '2026-03-01',     50, 'normal',   'e2', null),
  ('d', 'f7', 'c1', '2026-03-02',    -50, 'normal',   'e2', null)
) t(o, f, acct, day, amt, kind, env, xfer);
insert into transaction_splits (user_id, transaction_id, amount_cents, envelope_id, transfer_account_id)
select pg_temp.id(o, '00'), pg_temp.id(o, f), amt,
       case when env is not null then pg_temp.id(o, env) end,
       case when xfer is not null then pg_temp.id(o, xfer) end
from (values
  ('a', 'f1', -6000, 'e1', null), ('a', 'f1', -4000, 'e2', null),
  ('b', 'f1', -7000, 'e1', null), ('b', 'f1', -3000, null, 'c2'),
  -- c: equal parts, a part without envelope, a transfer part that has an envelope.
  ('c', 'f1', -2000, 'e2', null), ('c', 'f1', -2000, 'e2', null),
  ('c', 'f1', -1500, null, null), ('c', 'f1', -2500, 'e1', 'c2'),
  ('c', 'f3', -1000, 'e1', null), ('c', 'f3',   100, 'e2', null),
  -- Parts of parents that are not normal; a parent whose parts are all transfers.
  ('c', 'f6',  -700, 'e1', null),
  ('c', 'f7',  -800, 'e2', null), ('c', 'f7',  -500, null, 'c2'),
  ('c', 'f8',  -250, null, 'c2'), ('c', 'f8',  -250, null, 'c2')
) p(o, f, amt, env, xfer);

-- Every row of each function, so a missing, extra or duplicate row fails.
create function pg_temp.monthly(o text) returns text language sql as $$
  select string_agg(concat_ws(':', coalesce(right(envelope_id::text, 2), '-'), month, total_cents), ' '
                    order by month, coalesce(right(envelope_id::text, 2), '-') collate "C")
  from budget_monthly_totals(pg_temp.id(o, '00')) $$;
create function pg_temp.balances(o text) returns text language sql as $$
  select string_agg(concat_ws(':', right(account_id::text, 2), total_cents), ' ' order by account_id)
  from budget_account_totals(pg_temp.id(o, '00')) $$;

do $$
declare w record;
begin
  for w in select * from (values
    ('R-010', 'a', 'e1:2026-03:-6500 e2:2026-03:-4000', 'c1:-10500'),
    ('R-011, R-013', 'b', 'e1:2026-03:-7000', 'c1:-10000 c2:3000'),
    ('R-010, R-011, R-013', 'c',
     '-:2025-11:-1900 e2:2025-11:-4000 e1:2025-12:-1000 e2:2025-12:-500', 'c1:-17400 c2:9200'),
    ('R-012', 'd', '-:2026-01:5000 e1:2026-01:-1200 e1:2026-02:-800 e2:2026-03:0', 'c1:2700 c2:-1700')
  ) v(req, o, monthly, balances)
  loop
    if pg_temp.monthly(w.o) is distinct from w.monthly then
      raise exception 'FAIL %: monthly totals of % are %', w.req, w.o, pg_temp.monthly(w.o);
    end if;
    if pg_temp.balances(w.o) is distinct from w.balances then
      raise exception 'FAIL %: account totals of % are %', w.req, w.o, pg_temp.balances(w.o);
    end if;
  end loop;
end $$;

-- R-012: without parts, both functions return the same multiset as the 0001 functions, copied here.
create function pg_temp.monthly_0001(p_user uuid)
returns table (envelope_id uuid, month text, total_cents bigint) language sql stable as $$
  select t.envelope_id, to_char(t.date, 'YYYY-MM'), sum(t.amount_cents)::bigint
  from transactions t
  where t.user_id = p_user and t.kind = 'normal'
  group by t.envelope_id, to_char(t.date, 'YYYY-MM') $$;
create function pg_temp.balances_0001(p_user uuid)
returns table (account_id uuid, total_cents bigint) language sql stable as $$
  select s.acct, sum(s.delta)::bigint
  from (select t.account_id as acct, t.amount_cents as delta from transactions t where t.user_id = p_user
        union all
        select t.transfer_account_id, -t.amount_cents from transactions t
        where t.user_id = p_user and t.kind = 'transfer' and t.transfer_account_id is not null) s
  group by s.acct $$;
do $$
declare o text; u uuid;
begin
  foreach o in array array['d','e'] loop
    u := pg_temp.id(o, '00');
    if exists ((select * from budget_monthly_totals(u) except all select * from pg_temp.monthly_0001(u))
               union all (select * from pg_temp.monthly_0001(u) except all select * from budget_monthly_totals(u)))
       or exists ((select * from budget_account_totals(u) except all select * from pg_temp.balances_0001(u))
               union all (select * from pg_temp.balances_0001(u) except all select * from budget_account_totals(u))) then
      raise exception 'FAIL R-012: totals of % differ from the 0001 functions', o;
    end if;
  end loop;
end $$;

rollback;
