-- Schema tests. Run against a database that has database/migrations/ applied:
--   psql -v ON_ERROR_STOP=1 -f database/tests/schema_test.sql
-- Everything runs in one transaction and is rolled back. A failed assertion
-- raises an exception, so psql exits non-zero.

begin;

insert into users (id, email, password_hash) values
  ('00000000-0000-0000-0000-00000000000a', 'a@example.com', 'x'),
  ('00000000-0000-0000-0000-00000000000b', 'b@example.com', 'x');

insert into accounts (id, user_id, name, kind) values
  ('00000000-0000-0000-0000-0000000000a1', '00000000-0000-0000-0000-00000000000a', 'A checking', 'checking'),
  ('00000000-0000-0000-0000-0000000000a2', '00000000-0000-0000-0000-00000000000a', 'A card',     'credit'),
  ('00000000-0000-0000-0000-0000000000b1', '00000000-0000-0000-0000-00000000000b', 'B checking', 'checking');

insert into envelopes (id, user_id, name) values
  ('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-00000000000a', 'Food');

-- 1. Email is unique without regard to case.
do $$ begin
  insert into users (email, password_hash) values ('A@Example.COM', 'x');
  raise exception 'FAIL 1: duplicate email in other case was accepted';
exception when unique_violation then raise notice 'ok 1: email unique, case-insensitive';
end $$;

-- 2. A transaction cannot use an account of another user.
do $$ begin
  insert into transactions (user_id, account_id, date, amount_cents)
  values ('00000000-0000-0000-0000-00000000000a', '00000000-0000-0000-0000-0000000000b1', '2026-01-01', -100);
  raise exception 'FAIL 2: cross-user account reference was accepted';
exception when foreign_key_violation then raise notice 'ok 2: cross-user account rejected';
end $$;

-- 3. A transaction cannot use an envelope of another user.
do $$ begin
  insert into transactions (user_id, account_id, envelope_id, date, amount_cents)
  values ('00000000-0000-0000-0000-00000000000b', '00000000-0000-0000-0000-0000000000b1',
          '00000000-0000-0000-0000-0000000000e1', '2026-01-01', -100);
  raise exception 'FAIL 3: cross-user envelope reference was accepted';
exception when foreign_key_violation then raise notice 'ok 3: cross-user envelope rejected';
end $$;

-- 4. Unknown kind values are rejected.
do $$ begin
  insert into accounts (user_id, name, kind) values ('00000000-0000-0000-0000-00000000000a', 'x', 'bitcoin');
  raise exception 'FAIL 4: unknown account kind was accepted';
exception when check_violation then raise notice 'ok 4: account kind checked';
end $$;

-- Ledger for user A:
--   +5000 income on checking, -1200 food, -800 food in February,
--   transfer of 300 from checking to the card, starting balance -2000 on the card.
insert into transactions (id, user_id, account_id, envelope_id, transfer_account_id, date, amount_cents, kind, import_hash) values
  ('00000000-0000-0000-0000-0000000000f1', '00000000-0000-0000-0000-00000000000a', '00000000-0000-0000-0000-0000000000a1', null, null, '2026-01-01',  5000, 'normal', 'h1'),
  ('00000000-0000-0000-0000-0000000000f2', '00000000-0000-0000-0000-00000000000a', '00000000-0000-0000-0000-0000000000a1', '00000000-0000-0000-0000-0000000000e1', null, '2026-01-05', -1200, 'normal', null),
  ('00000000-0000-0000-0000-0000000000f3', '00000000-0000-0000-0000-00000000000a', '00000000-0000-0000-0000-0000000000a1', '00000000-0000-0000-0000-0000000000e1', null, '2026-02-03',  -800, 'normal', null),
  ('00000000-0000-0000-0000-0000000000f4', '00000000-0000-0000-0000-00000000000a', '00000000-0000-0000-0000-0000000000a1', null, '00000000-0000-0000-0000-0000000000a2', '2026-01-10', -300, 'transfer', null),
  ('00000000-0000-0000-0000-0000000000f5', '00000000-0000-0000-0000-00000000000a', '00000000-0000-0000-0000-0000000000a2', null, null, '2025-12-31', -2000, 'starting', null);

-- 5. The same import_hash cannot be inserted twice for one user.
do $$ begin
  insert into transactions (user_id, account_id, date, amount_cents, import_hash)
  values ('00000000-0000-0000-0000-00000000000a', '00000000-0000-0000-0000-0000000000a1', '2026-01-01', 5000, 'h1');
  raise exception 'FAIL 5: duplicate import_hash was accepted';
exception when unique_violation then raise notice 'ok 5: import_hash unique per user';
end $$;

-- 6. Account totals count both ends of a transfer.
do $$
declare checking bigint; card bigint;
begin
  select total_cents into checking from budget_account_totals('00000000-0000-0000-0000-00000000000a')
    where account_id = '00000000-0000-0000-0000-0000000000a1';
  select total_cents into card from budget_account_totals('00000000-0000-0000-0000-00000000000a')
    where account_id = '00000000-0000-0000-0000-0000000000a2';
  if checking is distinct from 2700 or card is distinct from -1700 then
    raise exception 'FAIL 6: account totals checking=% card=% (want 2700, -1700)', checking, card;
  end if;
  raise notice 'ok 6: account totals';
end $$;

-- 7. Monthly totals use only kind = normal, grouped by envelope and month.
do $$
declare n int; jan bigint;
begin
  select count(*) into n from budget_monthly_totals('00000000-0000-0000-0000-00000000000a');
  select total_cents into jan from budget_monthly_totals('00000000-0000-0000-0000-00000000000a')
    where envelope_id = '00000000-0000-0000-0000-0000000000e1' and month = '2026-01';
  if n <> 3 or jan is distinct from -1200 then
    raise exception 'FAIL 7: monthly totals rows=% food jan=% (want 3, -1200)', n, jan;
  end if;
  raise notice 'ok 7: monthly totals';
end $$;

-- 8. Deleting an envelope keeps its transactions and clears envelope_id only.
do $$
declare n int; owner uuid;
begin
  delete from envelopes where id = '00000000-0000-0000-0000-0000000000e1';
  select count(*) into n from transactions where id in ('00000000-0000-0000-0000-0000000000f2', '00000000-0000-0000-0000-0000000000f3') and envelope_id is null;
  select user_id into owner from transactions where id = '00000000-0000-0000-0000-0000000000f2';
  if n <> 2 or owner is distinct from '00000000-0000-0000-0000-00000000000a' then
    raise exception 'FAIL 8: after envelope delete: cleared=% owner=%', n, owner;
  end if;
  raise notice 'ok 8: envelope delete sets envelope_id null and keeps user_id';
end $$;

-- 9. Deleting a user removes all of that user's rows.
do $$
declare n int;
begin
  insert into app_state (user_id, data) values ('00000000-0000-0000-0000-00000000000a', '{"v":1}');
  delete from users where id = '00000000-0000-0000-0000-00000000000a';
  select (select count(*) from accounts where user_id = '00000000-0000-0000-0000-00000000000a')
       + (select count(*) from transactions where user_id = '00000000-0000-0000-0000-00000000000a')
       + (select count(*) from app_state where user_id = '00000000-0000-0000-0000-00000000000a')
    into n;
  if n <> 0 then raise exception 'FAIL 9: % rows left after user delete', n; end if;
  raise notice 'ok 9: user delete cascades';
end $$;

-- 10. A bad allocation month is rejected.
do $$ begin
  insert into envelopes (id, user_id, name) values ('00000000-0000-0000-0000-0000000000e2', '00000000-0000-0000-0000-00000000000b', 'Rent');
  insert into allocations (user_id, month, envelope_id, amount_cents)
  values ('00000000-0000-0000-0000-00000000000b', '2026-1', '00000000-0000-0000-0000-0000000000e2', 100);
  raise exception 'FAIL 10: bad month was accepted';
exception when check_violation then raise notice 'ok 10: allocation month checked';
end $$;

rollback;
