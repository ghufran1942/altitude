-- Category groups: a user's groups of envelopes (D-16).

-- ============================================================
-- category_groups
-- ============================================================
create table category_groups (
  id          uuid primary key default gen_random_uuid(),
  user_id     uuid not null references users (id) on delete cascade,
  name        text not null,
  sort_order  int not null default 0,
  archived    boolean not null default false,
  created_at  timestamptz not null default now(),
  unique (id, user_id)
);

-- ============================================================
-- envelopes.group_id: null = the envelope is in no group.
-- Deleting a group keeps its envelopes: only group_id is cleared.
-- ============================================================
alter table envelopes
  add column group_id uuid,
  add foreign key (group_id, user_id)
    references category_groups (id, user_id) on delete set null (group_id);
