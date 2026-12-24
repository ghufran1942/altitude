# Plans and plan settings

Plan IDs, `default` and `last-used`, full plan export, settings.

Sources: `sources/S1.md`, `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K6: old `/budgets/{budget_id}` paths in older changelog entries (S1-I77, S1-I84).
- K17: `data.default_plan` uses `nullable` (OpenAPI 3.0 keyword) in a 3.1.1 document (S3-I75).
- K18: `PlanDetail` declares `accounts` twice (S3-I86).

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

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-D2 (definition): Tag `Plans`: "Plans are the top-level container for your YNAB data; accounts, categories, payees, and transactions all belong to a plan."
- S3-R3 (required): Tag `Plans`: "Most endpoints require a plan_id, which can be obtained from "Get all plans"."
- S3-R4 (required): Tag `Plans`: "Alternatively, "last-used" can be used in place of a plan_id to specify the most recently used plan, and "default" can be used if [default plan selection](https://api.ynab.com/#oauth-default-plan) is enabled."
- S3-I4 (interface): `GET /plans`; operationId `getPlans`; tag `Plans`; summary "Get all plans"; description "Returns plans list with summary information"; parameters: `include_accounts` (query, required: not set, `{"type": "boolean"}`, description "Whether to include the list of plan accounts"); requestBody: none; responses (application/json): 200 "The list of plans" -> `PlanSummaryResponse`; 404 "No plans were found" -> `ErrorResponse`
- S3-I5 (interface): Parameter `plan_id` (in: path) description: "The id of the plan. "last-used" can be used to specify the last used plan and "default" can be used if default plan selection is enabled (see: https://api.ynab.com/#oauth-default-plan)."; the same description is on 40 operations: every operation with parameter `plan_id` except `POST /plans/{plan_id}/accounts`, `POST /plans/{plan_id}/categories`, `POST /plans/{plan_id}/category_groups`
- S3-I6 (interface): Parameter `last_knowledge_of_server` (in: query) description: "The starting server knowledge.  If provided, only entities that have changed since `last_knowledge_of_server` will be included."; the same description is on 11 operations: `GET /plans/{plan_id}`, `GET /plans/{plan_id}/accounts`, `GET /plans/{plan_id}/categories`, `GET /plans/{plan_id}/payees`, `GET /plans/{plan_id}/months`, `GET /plans/{plan_id}/transactions`, `GET /plans/{plan_id}/accounts/{account_id}/transactions`, `GET /plans/{plan_id}/categories/{category_id}/transactions`, `GET /plans/{plan_id}/payees/{payee_id}/transactions`, `GET /plans/{plan_id}/months/{month}/transactions`, `GET /plans/{plan_id}/scheduled_transactions`
- S3-R8 (required): `last_knowledge_of_server` (int64; the starting server knowledge): "If provided, only entities that have changed since `last_knowledge_of_server` will be included."
- S3-I7 (interface): `GET /plans/{plan_id}`; operationId `getPlanById`; tag `Plans`; summary "Get a plan"; description "Returns a single plan with all related entities.  This resource is effectively a full plan export."; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `last_knowledge_of_server` (query, required: not set, `{"type": "integer", "format": "int64"}`, description S3-I6); requestBody: none; responses (application/json): 200 "The requested plan" -> `PlanDetailResponse`; 404 "The specified plan was not found" -> `ErrorResponse`
- S3-D17 (definition): `GET /plans/{plan_id}` description: "This resource is effectively a full plan export."
- S3-I8 (interface): `GET /plans/{plan_id}/settings`; operationId `getPlanSettingsById`; tag `Plans`; summary "Get plan settings"; description "Returns settings for a plan"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); requestBody: none; responses (application/json): 200 "The requested plan settings" -> `PlanSettingsResponse`; 404 "The specified plan was not found" -> `ErrorResponse`
- S3-I75 (interface): Schema `PlanSummaryResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.plans` `{"type": "array", "items": {"$ref": "PlanSummary"}}` required; `data.default_plan` `{"allOf": [{"$ref": "PlanSummary"}], "nullable": true}` optional
- S3-I76 (interface): Schema `PlanSummary`: `{"type": "object"}`; required `["id", "name"]`; properties: id, name, last_modified_on, first_month, last_month, date_format, currency_format, accounts
- S3-I77 (interface): `PlanSummary.id`: `{"type": "string", "format": "uuid"}`; required: yes; nullable: no; description: none
- S3-I78 (interface): `PlanSummary.name`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I79 (interface): `PlanSummary.last_modified_on`: `{"type": "string", "format": "date-time"}`; required: no; nullable: no; description: "The last time any changes were made to the plan from either a web or mobile client"
- S3-I80 (interface): `PlanSummary.first_month`: `{"type": "string", "format": "date"}`; required: no; nullable: no; description: "The earliest plan month"
- S3-I81 (interface): `PlanSummary.last_month`: `{"type": "string", "format": "date"}`; required: no; nullable: no; description: "The latest plan month"
- S3-I82 (interface): `PlanSummary.date_format`: `{"$ref": "DateFormat"}`; required: no; nullable: yes (by $ref); description: none
- S3-I83 (interface): `PlanSummary.currency_format`: `{"$ref": "CurrencyFormat"}`; required: no; nullable: yes (by $ref); description: none
- S3-I84 (interface): `PlanSummary.accounts`: `{"type": "array", "items": {"$ref": "Account"}}`; required: no; nullable: no; description: "The plan accounts (only included if `include_accounts=true` specified as query parameter)"
- S3-R23 (required): `PlanSummary.accounts`: "The plan accounts (only included if `include_accounts=true` specified as query parameter)"
- S3-I85 (interface): Schema `PlanDetailResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.plan` `{"$ref": "PlanDetail"}` required; `data.server_knowledge` `{"type": "integer", "format": "int64"}` required "The knowledge of the server"
- S3-I86 (interface): Schema `PlanDetail`: `{"allOf": [{"$ref": "PlanSummary"}, {"type": "object"}]}`; allOf[1] properties: accounts, payees, payee_locations, category_groups, categories, months, transactions, subtransactions, scheduled_transactions, scheduled_subtransactions; `accounts` is declared in both `PlanSummary` and `allOf[1]`
- S3-I87 (interface): `PlanDetail.accounts`: `{"type": "array", "items": {"$ref": "Account"}}`; required: no; nullable: no; description: none
- S3-I88 (interface): `PlanDetail.payees`: `{"type": "array", "items": {"$ref": "Payee"}}`; required: no; nullable: no; description: none
- S3-I89 (interface): `PlanDetail.payee_locations`: `{"type": "array", "items": {"$ref": "PayeeLocation"}}`; required: no; nullable: no; description: none
- S3-I90 (interface): `PlanDetail.category_groups`: `{"type": "array", "items": {"$ref": "CategoryGroup"}}`; required: no; nullable: no; description: none
- S3-I91 (interface): `PlanDetail.categories`: `{"type": "array", "items": {"$ref": "CategoryBase"}}`; required: no; nullable: no; description: none
- S3-I92 (interface): `PlanDetail.months`: `{"type": "array", "items": {"$ref": "MonthDetailBase"}}`; required: no; nullable: no; description: none
- S3-I93 (interface): `PlanDetail.transactions`: `{"type": "array", "items": {"$ref": "TransactionSummaryBase"}}`; required: no; nullable: no; description: none
- S3-I94 (interface): `PlanDetail.subtransactions`: `{"type": "array", "items": {"$ref": "SubTransactionBase"}}`; required: no; nullable: no; description: none
- S3-I95 (interface): `PlanDetail.scheduled_transactions`: `{"type": "array", "items": {"$ref": "ScheduledTransactionDetail"}}`; required: no; nullable: no; description: none
- S3-I96 (interface): `PlanDetail.scheduled_subtransactions`: `{"type": "array", "items": {"$ref": "ScheduledSubTransaction"}}`; required: no; nullable: no; description: none
- S3-I97 (interface): Schema `PlanSettingsResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.settings` `{"$ref": "PlanSettings"}` required
- S3-I98 (interface): Schema `PlanSettings`: `{"type": "object"}`; required `["currency_format", "date_format"]`; properties: date_format, currency_format
- S3-I99 (interface): `PlanSettings.date_format`: `{"$ref": "DateFormat"}`; required: yes; nullable: yes (by $ref); description: none
- S3-I100 (interface): `PlanSettings.currency_format`: `{"$ref": "CurrencyFormat"}`; required: yes; nullable: yes (by $ref); description: none
