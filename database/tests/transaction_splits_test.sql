-- Schema tests for migration 0004_transaction_splits.sql (R-003, R-007, R-008, R-009; D-14, ST-24).
-- One transaction, rolled back. A failed assertion raises, so psql exits non-zero.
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
