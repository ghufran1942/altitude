# Category goals (targets)

Fields `goal_target`, `goal_target_date`, `goal_frequency`, `goal_needs_whole_amount` on create and update category.

Sources: `sources/S1.md`, `sources/S2.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K1: S1-X32 (v1.86) says `goal_frequency` cannot be combined with `goal_target_date`; S1-X28 (v1.91), S2-R7, S2-R8, S2-R13 allow it for monthly and yearly.
- K16: `goal_type` values are not enumerated.

## Items

- S2-I24 (interface): `goal_frequency`: `Type: string`, enum `monthly`, `weekly`, `yearly`
- S2-R6 (required): When specified, `goal_frequency` configures a recurring 'NEED' target of `goal_target` that repeats at this frequency, replacing any existing target, and requires `goal_target`.
- S2-R7 (required): `goal_frequency` 'yearly' also requires `goal_target_date`, the date the target is next due.
- S2-R8 (required): `goal_frequency` 'monthly' accepts an optional `goal_target_date`.
- S2-X2 (constraint): `goal_frequency` 'weekly' cannot be combined with `goal_target_date`.
- S2-X3 (constraint): `goal_frequency` is not supported for Credit Card Payment categories or categories paired to a loan account.
- S2-R9 (required): Omit `goal_frequency` to leave an existing target's cadence unchanged.
- S2-I25 (interface): `goal_needs_whole_amount`: `Type: boolean | null`; "Whether the goal requires the full target amount each period"; true configures the goal as 'Set aside another...', false configures it as 'Refill up to...'
- S2-X4 (constraint): `goal_needs_whole_amount` is only supported for 'NEED' goals, and not supported for Credit Card Payment categories or categories paired to a loan account.
- S2-I26 (interface): `goal_target`: `Type: integer | null`, `Format: int64`; "The goal target amount in milliunits format."
- S2-R10 (required): If `goal_target` is specified and a goal has not already been configured for the category, a monthly goal will be created for the category with this target amount.
- S2-R11 (required): If `goal_type` is not specified, it will default to 'NEED', or to 'MF' for Credit Card Payment categories and 'DEBT' for categories paired to a loan account.
- S2-X5 (constraint): `goal_target` must not be negative.
- S2-R12 (required): When updating a category, passing null for `goal_target` removes any existing target, and passing 0 does too, except for a Credit Card Payment category's 'TBD' (Pay Off Balance by Date) target, where 0 is a valid amount because the card's balance sets it; use null to remove that target.
- S2-I27 (interface): `goal_target_date`: `Type: string | null`, `Format: date`; "The goal target date in ISO format (e.g. 2016-12-01)."
- S2-X6 (constraint): `goal_target_date` is not supported for categories paired to a loan account.
- S2-R13 (required): When combined with a `goal_frequency` of 'monthly' or 'yearly', `goal_target_date` is the date the recurring target is next due.
- S2-X7 (constraint): `goal_target_date` is required for yearly targets, so it cannot be removed from one.
- S1-X28 (constraint): On creating or updating categories, `goal_target_date` can be combined with `goal_frequency` `monthly` or `yearly` (date the recurring target is next due); `yearly` requires `goal_target_date` and removing it from a yearly target is rejected; `weekly` cannot be combined with `goal_target_date`.
- S1-X29 (constraint): On creating or updating categories, `goal_target` 0 removes the target (same as `null`), except a Credit Card Payment "Pay Off Balance by Date" target where 0 is valid and `null` removes it; a negative `goal_target` is rejected.
- S1-X31 (constraint): A category paired to a loan account keeps its "DEBT" monthly payment target; `goal_target` sets the monthly payment amount; `goal_frequency`, `goal_target_date`, and `goal_needs_whole_amount` are not supported for these categories.
- S1-X32 (constraint): On creating or updating categories, `goal_frequency` `monthly`, `weekly`, or `yearly` configures a recurring "NEED" target of `goal_target` that replaces any existing target; `goal_frequency` requires `goal_target`, cannot be combined with `goal_target_date`, and is not supported for Credit Card Payment categories.
- S1-I69 (interface): On creating or updating categories, `goal_needs_whole_amount` `true` = "Set aside another" behavior, `false` = "Refill up to" behavior.
- S1-R43 (required): Updating a Credit Card Payment category with `goal_target` and no `goal_target_date` creates a "Pay Specific Amount Monthly" target; with both, a "Pay Off Balance by Date" target.
- S1-R44 (required): `goal_target` and `goal_target_date` can be set when creating or updating categories even with no goal; a "set aside (monthly)" goal is configured when `goal_target` is specified and a goal is not already configured; with `goal_target_date` the goal gets a "due on" date that repeats monthly.
- S1-X34 (constraint): Category `goal_target_month` is deprecated (still sent for backwards compatibility) and should not be used; use `goal_target_date`.
- S1-I82 (interface): Category responses include `goal_needs_whole_amount`: for `NEED` goals, "true" = always ask for the target amount in the new month ("Set Aside"), "false" = previous month category funding is used ("Refill"); `null` for other goal types.
- S1-I78 (interface): `PUT` and `DELETE` `/plans/{plan_id}/scheduled_transactions/{scheduled_transaction_id}` added; scheduled transaction `subtransactions` include `payee_name` and `category_name`; category `goal_target` can be updated via `PATCH /plans/{plan_id}/categories/{category_id}`.
