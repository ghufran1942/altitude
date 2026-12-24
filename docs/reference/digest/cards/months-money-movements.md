# Plan months and money movements

Month summaries (Ready to Assign, Age of Money) and money movements.

Sources: `sources/S1.md`, `sources/S2.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K14: delta support for money movements is not consistent between S1 and S2.

## Items

- S2-D6 (definition): Plan month: each plan contains one or more months, which is where Ready to Assign, Age of Money and category (assigned / activity / available) amounts are available.
- S2-I44 (interface): `GET /plans/{plan_id}/months` "Returns all plan months"; query `last_knowledge_of_server`; 200 `data.months[]` with fields `month` ("2026-12-24"), `note` (null), `income` (1), `budgeted` (1), `activity` (1), `to_be_budgeted` (1), `age_of_money` (null), `deleted` (true), `income_formatted`, `income_currency`, `budgeted_formatted`, `budgeted_currency`, `activity_formatted`, `activity_currency`, `to_be_budgeted_formatted`, `to_be_budgeted_currency`; plus `data.server_knowledge`; 404
- S2-I45 (interface): `GET /plans/{plan_id}/months/{month}` "Returns a single plan month"; 200 `data.month` with the S2-I44 month fields plus `categories[]`; no `server_knowledge`; 404
- S2-I30 (interface): Path parameter `month`: `Type: string`, `Format: date`, `required`; "The plan month in ISO format (e.g. 2016-12-01) ("current" can also be used to specify the current calendar month (UTC))"
- S2-D7 (definition): Money movement: a record of money moved between two categories, or between a category and Ready to Assign, within a plan month; movements performed together as a single action are linked by a money movement group.
- S2-I46 (interface): `GET /plans/{plan_id}/money_movements` "Returns all money movements"; no query parameters; 200 `data.money_movements[]` with fields `id` (uuid), `month` (null), `moved_at` (null), `note` (null), `money_movement_group_id` (null), `performed_by_user_id` (null), `from_category_id` (null), `to_category_id` (null), `amount` (1), `amount_formatted` (string), `amount_currency` (1); plus `data.server_knowledge`; 404
- S2-I47 (interface): `GET /plans/{plan_id}/months/{month}/money_movements` "Returns all money movements for a specific month"; 200 `data.money_movements[]`, `data.server_knowledge`; 404
- S2-I48 (interface): `GET /plans/{plan_id}/money_movement_groups` "Returns all money movement groups"; no query parameters; 200 `data.money_movement_groups[]` with fields `id` (uuid), `group_created_at` ("2026-12-24T02:20:01.866Z"), `month` ("2026-12-24"), `note` (null), `performed_by_user_id` (null); plus `data.server_knowledge`; 404
- S2-I49 (interface): `GET /plans/{plan_id}/months/{month}/money_movement_groups` "Returns all money movement groups for a specific month"; 200 `data.money_movement_groups[]`, `data.server_knowledge`; 404
- S1-I75 (interface): `GET /plans/{plan_id}/money_movements` and `GET /plans/{plan_id}/money_movement_groups` added, supporting Delta Requests; all `budget_id` parameter names changed to `plan_id`.
