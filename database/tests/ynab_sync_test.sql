-- Schema tests for migration 0002_ynab_sync.sql (R-001, R-002, R-004; D-2, D-4).
-- Run against a database that has database/migrations/ applied. One transaction,
-- rolled back. A failed assertion raises an exception, so psql exits non-zero.

begin;

insert into users (id, email, password_hash) values
  ('00000000-0000-0000-0000-00000000000a', 'ya@example.com', 'x'),
  ('00000000-0000-0000-0000-00000000000b', 'yb@example.com', 'x');

-- R-001: a second (user_id, kind, ynab_id) is rejected.
do $$ begin
  insert into ynab_links (user_id, kind, ynab_id, altitude_id)
  values ('00000000-0000-0000-0000-00000000000a', 'account', 'a', '00000000-0000-0000-0000-0000000000a1');
  insert into ynab_links (user_id, kind, ynab_id, altitude_id)
  values ('00000000-0000-0000-0000-00000000000a', 'account', 'a', '00000000-0000-0000-0000-0000000000a2');
  raise exception 'FAIL R-001: duplicate link was accepted';
exception when unique_violation then raise notice 'ok R-001: duplicate link rejected';
end $$;

-- R-001: same ynab_id with another kind, and the same key for another user, insert.
do $$
declare n int;
begin
  insert into ynab_links (user_id, kind, ynab_id, altitude_id)
  values ('00000000-0000-0000-0000-00000000000a', 'account', 'a', '00000000-0000-0000-0000-0000000000a1'),
         ('00000000-0000-0000-0000-00000000000a', 'category', 'a', '00000000-0000-0000-0000-0000000000c1'),
         ('00000000-0000-0000-0000-00000000000b', 'account', 'a', '00000000-0000-0000-0000-0000000000b1');
  select count(*) into n from ynab_links where ynab_id = 'a';
  if n <> 3 then raise exception 'FAIL R-001: % rows, expected 3', n; end if;
  raise notice 'ok R-001: other kind and other user accepted';
end $$;

-- R-002: kind payee is rejected.
do $$ begin
  insert into ynab_links (user_id, kind, ynab_id, altitude_id)
  values ('00000000-0000-0000-0000-00000000000a', 'payee', 'p', '00000000-0000-0000-0000-0000000000d1');
  raise exception 'FAIL R-002: kind payee was accepted';
exception when check_violation then raise notice 'ok R-002: kind payee rejected';
end $$;

-- R-002: each of the five kinds inserts.
do $$
declare n int;
begin
  insert into ynab_links (user_id, kind, ynab_id, altitude_id)
  select '00000000-0000-0000-0000-00000000000a', k, 'k-' || k, '00000000-0000-0000-0000-0000000000d1'
  from unnest(array['account','category_group','category','transaction','subtransaction']) as k;
  select count(*) into n from ynab_links where ynab_id like 'k-%';
  if n <> 5 then raise exception 'FAIL R-002: % kinds inserted, expected 5', n; end if;
  raise notice 'ok R-002: five kinds accepted';
end $$;

-- R-004: last_status running is rejected.
do $$ begin
  insert into ynab_sync_state (user_id, last_status)
  values ('00000000-0000-0000-0000-00000000000a', 'running');
  raise exception 'FAIL R-004: last_status running was accepted';
exception when check_violation then raise notice 'ok R-004: running rejected';
end $$;

-- R-004: ok, error and null insert and read back.
do $$
declare s1 text; s2 text; s3 text;
begin
  insert into ynab_sync_state (user_id, last_status) values ('00000000-0000-0000-0000-00000000000a', 'ok');
  update ynab_sync_state set last_status = 'error' where user_id = '00000000-0000-0000-0000-00000000000a';
  select last_status into s2 from ynab_sync_state where user_id = '00000000-0000-0000-0000-00000000000a';
  insert into ynab_sync_state (user_id, last_status) values ('00000000-0000-0000-0000-00000000000b', null);
  select last_status into s3 from ynab_sync_state where user_id = '00000000-0000-0000-0000-00000000000b';
  update ynab_sync_state set last_status = 'ok' where user_id = '00000000-0000-0000-0000-00000000000a';
  select last_status into s1 from ynab_sync_state where user_id = '00000000-0000-0000-0000-00000000000a';
  if s1 is distinct from 'ok' or s2 is distinct from 'error' or s3 is not null then
    raise exception 'FAIL R-004: read back %, %, %', s1, s2, s3;
  end if;
  raise notice 'ok R-004: ok, error and null accepted';
end $$;

rollback;
