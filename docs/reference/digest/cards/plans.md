# Plans and plan settings

Plan IDs, `default` and `last-used`, full plan export, settings.

Sources: `sources/S1.md`, `sources/S2.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K6: old `/budgets/{budget_id}` paths in older changelog entries (S1-I77, S1-I84).

## Items

- S2-D1 (definition): Plan: the top-level container for YNAB data; accounts, categories, payees, and transactions all belong to a plan.
- S2-R3 (required): Most endpoints require a `plan_id`, which can be obtained from "Get all plans".
- S2-R28 (required): Alternatively, "last-used" can be used in place of a plan_id to specify the most recently used plan, and "default" can be used if default plan selection is enabled.
- S2-I6 (interface): Path parameter `plan_id`: `Type: string`, `required`; "The id of the plan. "last-used" can be used to specify the last used plan and "default" can be used if default plan selection is enabled (see: https://api.ynab.com/#oauth-default-plan)."
- S2-I78 (interface): Path parameter `plan_id`: `Type: string`, `required`; "The id of the plan ("last-used" can be used to specify the last used plan and "default" can be used if default plan selection is enabled (see: https://api.ynab.com/#oauth-default-plan)" (text as printed: no closing parenthesis, no final period)
- S1-I18 (interface): With default plan selection, the value `default` can be passed in lieu of a `plan_id`, e.g. `https://api.ynab.com/v1/plans/default/accounts`.
- S2-I7 (interface): `GET /plans` "Returns plans list with summary information"; query `include_accounts` (`Type: boolean`): "Whether to include the list of plan accounts"; responses 200, 404
- S2-I8 (interface): `data.plans[]` and `data.default_plan`, each with fields `id` (uuid), `name` (string), `last_modified_on` ("2026-12-24T02:20:01.866Z"), `first_month` ("2026-12-24"), `last_month` ("2026-12-24"), `date_format`, `currency_format`, `accounts[]`
- S2-I9 (interface): `currency_format` fields: `iso_code` (string), `example_format` (string), `decimal_digits` (1), `decimal_separator` (string), `symbol_first` (true), `group_separator` (string), `currency_symbol` (string), `display_symbol` (true)
- S2-I10 (interface): `date_format` fields: `format` (string)
- S2-I11 (interface): `GET /plans/{plan_id}` "Returns a single plan with all related entities. This resource is effectively a full plan export."; query `last_knowledge_of_server`; responses 200, 404
- S2-I12 (interface): `data.plan` fields: `id`, `name`, `last_modified_on`, `first_month`, `last_month`, `date_format`, `currency_format`, `accounts[]`, `payees[]`, `payee_locations[]`, `category_groups[]`, `categories[]`, `months[]` (each month with `categories[]`), `transactions[]`, `subtransactions[]`, `scheduled_transactions[]`, `scheduled_subtransactions[]`; plus `data.server_knowledge` (1)
- S2-I16 (interface): `GET /plans/{plan_id}/settings` "Returns settings for a plan"; 200 `data.settings` with `date_format` and `currency_format`; 404
- S1-I65 (interface): The single plan response (`GET /plans/{plan_id}`) returns accounts (adding `balance_formatted`, `balance_currency`, `cleared_balance_formatted`, `cleared_balance_currency`, `uncleared_balance_formatted`, `uncleared_balance_currency`), scheduled transactions (adding `amount_formatted`, `amount_currency`, `account_name`, `payee_name`, `category_name`, `subtransactions`) and scheduled subtransactions (adding `amount_formatted`, `amount_currency`) with the same fields as their own endpoints.
- S1-I66 (interface): Scope: the single plan response (`GET /plans/{plan_id}`) named in item 1. "In the same response, a category's goal_snoozed_at is now returned in the same format as the category endpoints, with millisecond precision and a UTC Z suffix (for example 2026-10-05T08:00:00.120Z)."
- S1-I73 (interface): All endpoints use `/plans/{plan_id}` as the primary resource path instead of `/budgets/{budget_id}`; response keys renamed: `budgets` -> `plans`, `default_budget` -> `default_plan`, `budget` -> `plan`.
- S1-X33 (constraint): The previous `/budgets/{budget_id}` paths continue to work and return the original response key names, but are no longer documented.
