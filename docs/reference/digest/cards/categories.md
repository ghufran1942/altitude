# Categories and category groups

Category and category group read and write; month-scoped category amounts.

Sources: `sources/S1.md`, `sources/S2.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K9: S2-I31 says amounts are for the current plan month though it takes {month}.
- K15: S2-I23 example body is `{"category": null}` though `category` is required.

## Items

- S2-D3 (definition): Categories: the categories for a plan, organized into category groups; category amounts (assigned, activity, available) are specific to a month, and can be read and updated through the month-scoped category endpoints.
- S2-I21 (interface): `GET /plans/{plan_id}/categories` "Returns all categories grouped by category group"; query `last_knowledge_of_server`; 200 `data.category_groups[]` (fields `id`, `name`, `hidden`, `internal`, `deleted`, `categories[]`) and `data.server_knowledge`; 404
- S2-R5 (required): Amounts (assigned, activity, available, etc.) are specific to the current plan month (UTC).
- S2-I22 (interface): Category fields: `id`, `category_group_id`, `category_group_name`, `name`, `hidden`, `internal`, `original_category_group_id` (null), `note` (null), `budgeted` (1), `activity` (1), `balance` (1), `goal_type` ("TB"), `goal_needs_whole_amount`, `goal_day`, `goal_cadence`, `goal_cadence_frequency`, `goal_creation_month`, `goal_target`, `goal_target_month`, `goal_target_date`, `goal_percentage_complete`, `goal_months_to_budget`, `goal_under_funded`, `goal_overall_funded`, `goal_overall_left`, `goal_snoozed_at` (`goal_needs_whole_amount` to `goal_snoozed_at` null in example), `deleted`, `balance_formatted`, `balance_currency`, `activity_formatted`, `activity_currency`, `budgeted_formatted`, `budgeted_currency`, `goal_target_formatted`, `goal_target_currency`, `goal_under_funded_formatted`, `goal_under_funded_currency` (these four null in example), then "[Additional Properties Truncated]"
- S2-I28 (interface): `GET /plans/{plan_id}/categories/{category_id}` "Returns a single category"; path `category_id` (`Type: string`, `required`); 200 `data.category` (no `server_knowledge`); 404
- S2-I82 (interface): Path parameter `category_id`: `Type: string`, `required`; "The id of the category"
- S2-I23 (interface): `POST /plans/{plan_id}/categories` "Creates a new category"; body `category` (`required`) with `category_group_id` (`Type: string`, `Format: uuid`, `required`), `name` (`Type: string | null`, `required`), `goal_frequency`, `goal_needs_whole_amount`, `goal_target`, `goal_target_date`, `note` (`Type: string | null`); example `{"category": null}`; 201 `data.category`, `data.server_knowledge`; 400
- S2-I81 (interface): Body description: "The category to create."
- S2-X1 (constraint): An internal category group may not be specified as `category_group_id`.
- S2-I29 (interface): `PATCH /plans/{plan_id}/categories/{category_id}`; body `category` (`required`) with optional `category_group_id` (uuid), `goal_frequency`, `goal_needs_whole_amount`, `goal_target`, `goal_target_date`, `name` (`string | null`), `note` (`string | null`); 200 `data.category`, `data.server_knowledge`; 400
- S2-I100 (interface): Request body example: `{"category": {"name": null, "note": null, "category_group_id": "", "goal_target": null, "goal_target_date": null, "goal_needs_whole_amount": null, "goal_frequency": "monthly"}}`
- S2-I83 (interface): Body description: "The category to update"
- S2-I30 (interface): Path parameter `month`: `Type: string`, `Format: date`, `required`; "The plan month in ISO format (e.g. 2016-12-01) ("current" can also be used to specify the current calendar month (UTC))"
- S2-I31 (interface): `GET /plans/{plan_id}/months/{month}/categories/{category_id}` "Returns a single category for a specific plan month. Amounts (assigned, activity, available, etc.) are specific to the current plan month (UTC)."; 200 `data.category`; 404
- S2-I32 (interface): `PATCH /plans/{plan_id}/months/{month}/categories/{category_id}`; body `category` (`Type: SaveMonthCategory`, `required`), example `{"category": {"budgeted": 1}}`; 200 `data.category`, `data.server_knowledge`; 400
- S2-I84 (interface): Body description: "The category to update." (sentence 2 is S2-R14)
- S2-R14 (required): Only the budgeted (assigned) amount can be updated, and any other fields specified will be ignored.
- S2-I33 (interface): `POST /plans/{plan_id}/category_groups` "Creates a new category group"; body `category_group` (`Type: SaveCategoryGroup`, `required`), example `{"category_group": {"name": ""}}`; 201 `data.category_group` (`id`, `name`, `hidden`, `internal`, `deleted`), `data.server_knowledge`; 400
- S2-I85 (interface): Body description: "The category group to create."
- S2-I34 (interface): `PATCH /plans/{plan_id}/category_groups/{category_group_id}`; path `category_group_id` (`Type: string`, `required`); body `category_group` (`Type: SaveCategoryGroup`, `required`), example `{"category_group": {"name": ""}}`; 200 `data.category_group`, `data.server_knowledge`; 400
- S2-I86 (interface): Path parameter `category_group_id` description: "The id of the category group"
- S2-I87 (interface): Body description: "The category group to update"
- S1-I68 (interface): Category and category group responses include boolean `internal`: true when the resource is internally used and not user generated.
- S1-I74 (interface): `POST /plans/{plan_id}/categories`, `POST /plans/{plan_id}/category_groups` and `PATCH /plans/{plan_id}/category_groups/{category_group_id}` added.
- S1-I76 (interface): Category responses expose the `goal_snoozed_at` timestamp.
- S1-I84 (interface): `server_knowledge` removed from single category responses (`GET budgets/{budget_id}/months/{month}/categories/{category_id}`, `GET budgets/{budget_id}/categories/{category_id}`); these endpoints do not support delta requests.
