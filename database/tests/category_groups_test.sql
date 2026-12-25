-- Schema tests for migration 0003_category_groups.sql (R-005, R-006; D-16, ST-24).
-- Run against a database that has database/migrations/ applied. One transaction,
-- rolled back. A failed assertion raises an exception, so psql exits non-zero.

begin;

insert into users (id, email, password_hash) values
  ('00000000-0000-0000-0000-00000000000a', 'ga@example.com', 'x'),
  ('00000000-0000-0000-0000-00000000000b', 'gb@example.com', 'x');

-- D-16: columns, types and nullability of category_groups and envelopes.group_id.
do $$
declare got text; want text;
begin
  select string_agg(column_name || ':' || data_type || ':' || is_nullable, ', ' order by column_name)
    into got from information_schema.columns where table_name = 'category_groups';
  want := 'archived:boolean:NO, created_at:timestamp with time zone:NO, id:uuid:NO, '
       || 'name:text:NO, sort_order:integer:NO, user_id:uuid:NO';
  if got is distinct from want then raise exception 'FAIL D-16: category_groups is %', got; end if;
  select data_type || ':' || is_nullable into got from information_schema.columns
    where table_name = 'envelopes' and column_name = 'group_id';
  if got is distinct from 'uuid:YES' then raise exception 'FAIL D-16: envelopes.group_id is %', got; end if;
  raise notice 'ok D-16: columns';
end $$;

-- D-16: defaults. A1 and A2 are groups of user A, B1 of user B.
insert into category_groups (id, user_id, name) values
  ('00000000-0000-0000-0000-0000000000a1', '00000000-0000-0000-0000-00000000000a', 'A1'),
  ('00000000-0000-0000-0000-0000000000a2', '00000000-0000-0000-0000-00000000000a', 'A2'),
  ('00000000-0000-0000-0000-0000000000b1', '00000000-0000-0000-0000-00000000000b', 'B1');
do $$
declare g category_groups; new_id uuid;
begin
  select * into g from category_groups where id = '00000000-0000-0000-0000-0000000000a1';
  if g.sort_order is distinct from 0 or g.archived is distinct from false or g.created_at is distinct from now() then
    raise exception 'FAIL D-16: defaults are %, %, %', g.sort_order, g.archived, g.created_at;
  end if;
  insert into category_groups (user_id, name)
  values ('00000000-0000-0000-0000-00000000000a', 'generated id') returning id into new_id;
  if new_id is null then raise exception 'FAIL D-16: id has no default'; end if;
  delete from category_groups where id = new_id;
  raise notice 'ok D-16: defaults';
end $$;

-- D-16: id is the key by itself; ST-24: the owner must be a user.
do $$ begin
  insert into category_groups (id, user_id, name)
  values ('00000000-0000-0000-0000-0000000000a1', '00000000-0000-0000-0000-00000000000b', 'same id');
  raise exception 'FAIL D-16: duplicate group id was accepted';
exception when unique_violation then raise notice 'ok D-16: group id unique';
end $$;
do $$ begin
  insert into category_groups (user_id, name) values ('00000000-0000-0000-0000-00000000000c', 'no owner');
  raise exception 'FAIL ST-24: group of an unknown user was accepted';
exception when foreign_key_violation then raise notice 'ok ST-24: unknown user rejected';
end $$;

-- E1, E2 in A1; E3 in A2; E4 of user B in B1; E5 has no group.
insert into envelopes (id, user_id, name, group_id) values
  ('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-00000000000a', 'E1', '00000000-0000-0000-0000-0000000000a1'),
  ('00000000-0000-0000-0000-0000000000e2', '00000000-0000-0000-0000-00000000000a', 'E2', '00000000-0000-0000-0000-0000000000a1'),
  ('00000000-0000-0000-0000-0000000000e3', '00000000-0000-0000-0000-00000000000a', 'E3', '00000000-0000-0000-0000-0000000000a2'),
  ('00000000-0000-0000-0000-0000000000e4', '00000000-0000-0000-0000-00000000000b', 'E4', '00000000-0000-0000-0000-0000000000b1');
insert into envelopes (id, user_id, name)
values ('00000000-0000-0000-0000-0000000000e5', '00000000-0000-0000-0000-00000000000b', 'E5');

-- R-005: user B cannot move an envelope into a group of user A.
do $$ begin
  update envelopes set group_id = '00000000-0000-0000-0000-0000000000a1'
  where id = '00000000-0000-0000-0000-0000000000e4';
  raise exception 'FAIL R-005: cross-user group was accepted on update';
exception when foreign_key_violation then raise notice 'ok R-005: cross-user update rejected';
end $$;

-- R-005: nor user A into a group of user B, on insert.
do $$ begin
  insert into envelopes (user_id, name, group_id)
  values ('00000000-0000-0000-0000-00000000000a', 'x', '00000000-0000-0000-0000-0000000000b1');
  raise exception 'FAIL R-005: cross-user group was accepted on insert';
exception when foreign_key_violation then raise notice 'ok R-005: cross-user insert rejected';
end $$;

-- R-006: deleting A1 keeps E1 and E2 without a group; other envelopes keep theirs.
delete from category_groups where id = '00000000-0000-0000-0000-0000000000a1';
do $$
declare got text;
begin
  select string_agg(name || ':' || right(user_id::text, 1) || ':' || coalesce(right(group_id::text, 2), '-'),
                    ' ' order by name)
    into got from envelopes;
  if got is distinct from 'E1:a:- E2:a:- E3:a:a2 E4:b:b1 E5:b:-' then
    raise exception 'FAIL R-006: envelopes are %', got;
  end if;
  raise notice 'ok R-006: envelopes kept, group_id null';
end $$;

-- ST-24: deleting a user deletes that user's groups only.
delete from users where id = '00000000-0000-0000-0000-00000000000a';
do $$
declare got text;
begin
  select string_agg(name, ' ' order by name) into got from category_groups;
  if got is distinct from 'B1' then raise exception 'FAIL ST-24: groups left: %', got; end if;
  raise notice 'ok ST-24: groups deleted with their user';
end $$;

rollback;
