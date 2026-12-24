# Changelog: versions and dates

Version history from S1; each entry's content is on its topic card.

Sources: `sources/S1.md`, `sources/S2.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K5: v1.71 (2024-06-03) is dated before v1.70 (2024-06-12).
- K6: older entries use `/budgets/{budget_id}` paths.

## Items

- S1-C24 (constant): API v1.0 initial release 2018-06-19; latest changelog entry in this snapshot: v1.95, 2026-12-02.
- S1-C25 (constant): v1.1 - v1.67, 2024-02-20: "Various new features and enhancements."
- S2-C1 (constant): API document version `v1.95.0`; OpenAPI version `OAS 3.1.1`
- S1-X24 (constraint): Creating or updating payees rejects a `name` that another payee already has (ignoring case) or that starts with `Transfer : `, `Starting Balance`, `Manual Balance Adjustment` or `Reconciliation Balance Adjustment`; only a `name` that changes is checked.
- S1-X25 (constraint): Updating a transfer payee's `name` is rejected.
- S1-I63 (interface): `DELETE /plans/{plan_id}/payees/{payee_id}` deletes a payee; `replacement_payee_id` moves its transactions, scheduled transactions, rename rules and locations to another payee; without it they are left with no payee.
- S1-X26 (constraint): Transfer payees and the Starting Balance and balance adjustment payees cannot be deleted.
- S1-I64 (interface): Payees include `hidden`, `categorization` and `default_category_id`; `categorization` = `history` (new transactions use the category from the payee's recent transactions), `fixed` (always a category chosen for the payee) or `none` (not auto-categorized); `default_category_id` = category new transactions are assigned, or `null`.
- S1-X27 (constraint): `PATCH` payee accepts `hidden`, `categorization`, `default_category_id`; `default_category_id` is used only with `categorization` `fixed` and must be Ready to Assign or a visible non-credit-card-payment category; transfer payees cannot be hidden or recategorized; deleted payees can no longer be updated, even with `last_knowledge_of_server`.
- S1-R40 (required): Creating or updating transactions with an `import_id` renames `payee_name` using the payee rename rules of linked-account imports: starts-with and ends-with rules apply, a rule with blank text no longer matches every payee name, and an exact match wins over a contains match.
- S1-R41 (required): On creating or updating transactions, `payee_name` matches an existing payee regardless of case (`starbucks` uses existing `Starbucks`).
- S1-R42 (required): Updating a transaction on a loan account keeps its `debt_transaction_type` (e.g. `interest`, `escrow`) if it still fits the amount; previously updates reset it to `charge`, `credit` or `payment`.
- S1-X28 (constraint): On creating or updating categories, `goal_target_date` can be combined with `goal_frequency` `monthly` or `yearly` (date the recurring target is next due); `yearly` requires `goal_target_date` and removing it from a yearly target is rejected; `weekly` cannot be combined with `goal_target_date`.
- S1-X29 (constraint): On creating or updating categories, `goal_target` 0 removes the target (same as `null`), except a Credit Card Payment "Pay Off Balance by Date" target where 0 is valid and `null` removes it; a negative `goal_target` is rejected.
- S1-I65 (interface): The single plan response (`GET /plans/{plan_id}`) returns accounts (adding `balance_formatted`, `balance_currency`, `cleared_balance_formatted`, `cleared_balance_currency`, `uncleared_balance_formatted`, `uncleared_balance_currency`), scheduled transactions (adding `amount_formatted`, `amount_currency`, `account_name`, `payee_name`, `category_name`, `subtransactions`) and scheduled subtransactions (adding `amount_formatted`, `amount_currency`) with the same fields as their own endpoints.
- S1-I66 (interface): Scope: the single plan response (`GET /plans/{plan_id}`) named in item 1. "In the same response, a category's goal_snoozed_at is now returned in the same format as the category endpoints, with millisecond precision and a UTC Z suffix (for example 2026-10-05T08:00:00.120Z)."
- S1-X30 (constraint): `POST /plans/{plan_id}/transactions/import` (import transactions endpoint) is deprecated: "This endpoint is no longer needed because YNAB now automatically imports transactions on linked accounts.  Requests are still accepted for backwards compatibility but no import is performed and the response will always contain an empty list of transaction ids."
- S1-X31 (constraint): A category paired to a loan account keeps its "DEBT" monthly payment target; `goal_target` sets the monthly payment amount; `goal_frequency`, `goal_target_date`, and `goal_needs_whole_amount` are not supported for these categories.
- S1-X32 (constraint): On creating or updating categories, `goal_frequency` `monthly`, `weekly`, or `yearly` configures a recurring "NEED" target of `goal_target` that replaces any existing target; `goal_frequency` requires `goal_target`, cannot be combined with `goal_target_date`, and is not supported for Credit Card Payment categories.
- S1-C22 (constant): Plan, account, category and payee transaction listings: `since_date` defaults to one year ago when not specified; pass an explicit `since_date` to retrieve older transactions.
- S1-I67 (interface): `until_date` query parameter on plan, account, category, payee and month transaction listings: only transactions on or before this date are included.
- S1-I68 (interface): Category and category group responses include boolean `internal`: true when the resource is internally used and not user generated.
- S1-I69 (interface): On creating or updating categories, `goal_needs_whole_amount` `true` = "Set aside another" behavior, `false` = "Refill up to" behavior.
- S1-R43 (required): Updating a Credit Card Payment category with `goal_target` and no `goal_target_date` creates a "Pay Specific Amount Monthly" target; with both, a "Pay Off Balance by Date" target.
- S1-I70 (interface): Account, category, transaction, scheduled transaction, month and money movement responses include `..._formatted` (amount formatted in the plan's currency format, e.g. "$1,234.56") and `..._currency` (decimal currency value, e.g. 1234.56) fields.
- S1-I71 (interface): `POST /plans/{plan_id}/accounts` account types: `checking`, `savings`, `cash`, `creditCard` (v1.80), `otherAsset`, `otherLiability` (v1.82).
- S1-I72 (interface): `POST /plans/{plan_id}/payees` creates payees.
- S1-I73 (interface): All endpoints use `/plans/{plan_id}` as the primary resource path instead of `/budgets/{budget_id}`; response keys renamed: `budgets` -> `plans`, `default_budget` -> `default_plan`, `budget` -> `plan`.
- S1-X33 (constraint): The previous `/budgets/{budget_id}` paths continue to work and return the original response key names, but are no longer documented.
- S1-I74 (interface): `POST /plans/{plan_id}/categories`, `POST /plans/{plan_id}/category_groups` and `PATCH /plans/{plan_id}/category_groups/{category_group_id}` added.
- S1-R44 (required): `goal_target` and `goal_target_date` can be set when creating or updating categories even with no goal; a "set aside (monthly)" goal is configured when `goal_target` is specified and a goal is not already configured; with `goal_target_date` the goal gets a "due on" date that repeats monthly.
- S1-X34 (constraint): Category `goal_target_month` is deprecated (still sent for backwards compatibility) and should not be used; use `goal_target_date`.
- S1-I75 (interface): `GET /plans/{plan_id}/money_movements` and `GET /plans/{plan_id}/money_movement_groups` added, supporting Delta Requests; all `budget_id` parameter names changed to `plan_id`.
- S1-C23 (constant): Account field `debt_original_balance` is deprecated and always `null` in responses.
- S1-I76 (interface): Category responses expose the `goal_snoozed_at` timestamp.
- S1-I77 (interface): `GET budgets/{budget_id}/transactions/{transaction_id}` no longer returns a `transaction_ids` object; `POST /budgets/:{budget_id}/transactions` and `PATCH /budgets/{budget_id}/transactions` responses include `transaction_ids`.
- S1-I78 (interface): `PUT` and `DELETE` `/plans/{plan_id}/scheduled_transactions/{scheduled_transaction_id}` added; scheduled transaction `subtransactions` include `payee_name` and `category_name`; category `goal_target` can be updated via `PATCH /plans/{plan_id}/categories/{category_id}`.
- S1-I79 (interface): A `429 Too Many Requests` response no longer includes an `X-Rate-Limit` response header.
- S1-I80 (interface): `GET /plans/{plan_id}/months/{month}/transactions` returns transactions for a specific month.
- S1-I81 (interface): `POST /plans/{plan_id}/scheduled_transactions` creates scheduled transactions.
- S1-I82 (interface): Category responses include `goal_needs_whole_amount`: for `NEED` goals, "true" = always ask for the target amount in the new month ("Set Aside"), "false" = previous month category funding is used ("Refill"); `null` for other goal types.
- S1-I83 (interface): `PATCH /plans/{plan_id}/payees/{payee_id}` updates a payee's name.
- S1-I84 (interface): `server_knowledge` removed from single category responses (`GET budgets/{budget_id}/months/{month}/categories/{category_id}`, `GET budgets/{budget_id}/categories/{category_id}`); these endpoints do not support delta requests.
- S1-I85 (interface): `flag_name` added to all `transaction` and `scheduled_transaction` responses.
