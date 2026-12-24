# Category goals (targets)

Fields `goal_target`, `goal_target_date`, `goal_frequency`, `goal_needs_whole_amount` on create and update category.

Sources: `sources/S1.md`, `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K1: S1-X32 (v1.86) says `goal_frequency` cannot be combined with `goal_target_date`; S1-X28 (v1.91), S2-R7, S2-R8, S2-R13 allow it for monthly and yearly.
- K16: partly resolved: S3-I159 lists `goal_type` values `TB`, `TBD`, `MF`, `NEED`, `DEBT`, null; `DEBT` has no stated meaning.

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

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-I159 (interface): `CategoryBase.goal_type`: `{"type": ["string", "null"], "enum": ["TB", "TBD", "MF", "NEED", "DEBT", null]}`; required: no; nullable: yes; description: "The type of goal, if the category has a goal (TB='Target Category Balance', TBD='Target Category Balance by Date', MF='Monthly Funding', NEED='Plan Your Spending')"
- S3-D24 (definition): `goal_type` code: "TB='Target Category Balance'"
- S3-D25 (definition): `goal_type` code: "TBD='Target Category Balance by Date'"
- S3-D26 (definition): `goal_type` code: "MF='Monthly Funding'"
- S3-D27 (definition): `goal_type` code: "NEED='Plan Your Spending'"
- S3-I160 (interface): `CategoryBase.goal_needs_whole_amount`: `{"type": ["boolean", "null"], "default": null}`; required: no; nullable: yes; description: "Indicates the monthly rollover behavior for "NEED"-type goals. When "true", the goal will always ask for the target amount in the new month ("Set Aside"). When "false", previous month category funding is used ("Refill"). For other goal types, this field will be null."
- S3-D28 (definition): `CategoryBase.goal_needs_whole_amount` ("Indicates the monthly rollover behavior for "NEED"-type goals."): "When "true", the goal will always ask for the target amount in the new month ("Set Aside")."
- S3-D29 (definition): `CategoryBase.goal_needs_whole_amount`: "When "false", previous month category funding is used ("Refill")."
- S3-R29 (required): `CategoryBase.goal_needs_whole_amount` (goal types other than "NEED"): "For other goal types, this field will be null."
- S3-I161 (interface): `CategoryBase.goal_day`: `{"type": ["integer", "null"], "format": "int32"}`; required: no; nullable: yes; description: "A day offset modifier for the goal's due date. When goal_cadence is 2 (Weekly), this value specifies which day of the week the goal is due (0 = Sunday, 6 = Saturday). Otherwise, this value specifies which day of the month the goal is due (1 = 1st, 31 = 31st, null = Last day of Month)."
- S3-C4 (constant): `CategoryBase.goal_day` (integer, int32, nullable): "When goal_cadence is 2 (Weekly), this value specifies which day of the week the goal is due (0 = Sunday, 6 = Saturday)."
- S3-C5 (constant): `CategoryBase.goal_day` (sentence after S3-C4): "Otherwise, this value specifies which day of the month the goal is due (1 = 1st, 31 = 31st, null = Last day of Month)."
- S3-I162 (interface): `CategoryBase.goal_cadence`: `{"type": ["integer", "null"], "format": "int32"}`; required: no; nullable: yes; description: "The goal cadence. Value in range 0-14. There are two subsets of these values which behave differently. For values 0, 1, 2, and 13, the goal's due date repeats every goal_cadence * goal_cadence_frequency, where 0 = None, 1 = Monthly, 2 = Weekly, and 13 = Yearly. For example, goal_cadence 1 with goal_cadence_frequency 2 means the goal is due every other month. For values 3-12 and 14, goal_cadence_frequency is ignored and the goal's due date repeats every goal_cadence, where 3 = Every 2 Months, 4 = Every 3 Months, ..., 12 = Every 11 Months, and 14 = Every 2 Years."
- S3-C6 (constant): `CategoryBase.goal_cadence` (integer, int32, nullable): "Value in range 0-14."
- S3-F1 (formula): goal_cadence = `CategoryBase.goal_cadence` ("The goal cadence."); goal_cadence_frequency = `CategoryBase.goal_cadence_frequency` ("The goal cadence frequency."): "For values 0, 1, 2, and 13, the goal's due date repeats every goal_cadence * goal_cadence_frequency, where 0 = None, 1 = Monthly, 2 = Weekly, and 13 = Yearly."
- S3-C7 (constant): Example for `goal_cadence` and `goal_cadence_frequency`: "For example, goal_cadence 1 with goal_cadence_frequency 2 means the goal is due every other month."
- S3-C8 (constant): `CategoryBase.goal_cadence`: "For values 3-12 and 14, goal_cadence_frequency is ignored and the goal's due date repeats every goal_cadence, where 3 = Every 2 Months, 4 = Every 3 Months, ..., 12 = Every 11 Months, and 14 = Every 2 Years."
- S3-I163 (interface): `CategoryBase.goal_cadence_frequency`: `{"type": ["integer", "null"], "format": "int32"}`; required: no; nullable: yes; description: "The goal cadence frequency. When goal_cadence is 0, 1, 2, or 13, a goal's due date repeats every goal_cadence * goal_cadence_frequency. For example, goal_cadence 1 with goal_cadence_frequency 2 means the goal is due every other month.  When goal_cadence is 3-12 or 14, goal_cadence_frequency is ignored."
- S3-R30 (required): `CategoryBase.goal_cadence_frequency`: "When goal_cadence is 3-12 or 14, goal_cadence_frequency is ignored."
- S3-I164 (interface): `CategoryBase.goal_creation_month`: `{"type": ["string", "null"], "format": "date"}`; required: no; nullable: yes; description: "The month a goal was created"
- S3-I165 (interface): `CategoryBase.goal_target`: `{"type": ["integer", "null"], "format": "int64"}`; required: no; nullable: yes; description: "The goal target amount in milliunits"
- S3-I166 (interface): `CategoryBase.goal_target_month`: `{"type": ["string", "null"], "format": "date"}`; required: no; nullable: yes; description: "DEPRECATED: No longer used.  Use `goal_target_date` instead."
- S3-R31 (required): `CategoryBase.goal_target_month`: "DEPRECATED: No longer used.  Use `goal_target_date` instead."
- S3-I167 (interface): `CategoryBase.goal_target_date`: `{"type": ["string", "null"], "format": "date"}`; required: no; nullable: yes; description: "The target date for the goal to be completed.  Only some goal types specify this date."
- S3-R32 (required): `CategoryBase.goal_target_date`: "Only some goal types specify this date."
- S3-I168 (interface): `CategoryBase.goal_percentage_complete`: `{"type": ["integer", "null"], "format": "int32"}`; required: no; nullable: yes; description: "The percentage completion of the goal"
- S3-I169 (interface): `CategoryBase.goal_months_to_budget`: `{"type": ["integer", "null"], "format": "int32"}`; required: no; nullable: yes; description: "The number of months, including the current month, left in the current goal period."
- S3-D30 (definition): `CategoryBase.goal_months_to_budget`: "The number of months, including the current month, left in the current goal period."
- S3-I170 (interface): `CategoryBase.goal_under_funded`: `{"type": ["integer", "null"], "format": "int64"}`; required: no; nullable: yes; description: "The amount of funding still needed in the current month to stay on track towards completing the goal within the current goal period. This amount will generally correspond to the 'Underfunded' amount in the web and mobile clients except when viewing a category with a Needed for Spending Goal in a future month.  The web and mobile clients will ignore any funding from a prior goal period when viewing category with a Needed for Spending Goal in a future month."
- S3-D31 (definition): `CategoryBase.goal_under_funded`: "The amount of funding still needed in the current month to stay on track towards completing the goal within the current goal period."
- S3-I171 (interface): `CategoryBase.goal_overall_funded`: `{"type": ["integer", "null"], "format": "int64"}`; required: no; nullable: yes; description: "The total amount funded towards the goal within the current goal period."
- S3-D32 (definition): `CategoryBase.goal_overall_funded`: "The total amount funded towards the goal within the current goal period."
- S3-I172 (interface): `CategoryBase.goal_overall_left`: `{"type": ["integer", "null"], "format": "int64"}`; required: no; nullable: yes; description: "The amount of funding still needed to complete the goal within the current goal period."
- S3-D33 (definition): `CategoryBase.goal_overall_left`: "The amount of funding still needed to complete the goal within the current goal period."
- S3-I173 (interface): `CategoryBase.goal_snoozed_at`: `{"type": ["string", "null"], "format": "date-time"}`; required: no; nullable: yes; description: "The date/time the goal was snoozed.  If the goal is not snoozed, this will be null."
- S3-R33 (required): `CategoryBase.goal_snoozed_at`: "If the goal is not snoozed, this will be null."
- S3-I299 (interface): `SaveCategory.goal_target`: `{"type": ["integer", "null"], "format": "int64"}`; required: no; nullable: yes; description: "The goal target amount in milliunits format.  If value is specified and goal has not already been configured for category, a monthly goal will be created for the category with this target amount.  If goal_type is not specified, it will default to 'NEED', or to 'MF' for Credit Card Payment categories and 'DEBT' for categories paired to a loan account. Must not be negative. When updating a category, passing null removes any existing target. Passing 0 does too, except for a Credit Card Payment category's 'TBD' (Pay Off Balance by Date) target, where 0 is a valid amount because the card's balance sets it. Use null to remove that target."
- S3-R60 (required): `SaveCategory.goal_target`: "If value is specified and goal has not already been configured for category, a monthly goal will be created for the category with this target amount."
- S3-R61 (required): `SaveCategory.goal_target`: "If goal_type is not specified, it will default to 'NEED', or to 'MF' for Credit Card Payment categories and 'DEBT' for categories paired to a loan account."
- S3-X21 (constraint): `SaveCategory.goal_target`: "Must not be negative."
- S3-R62 (required): `SaveCategory.goal_target`: "When updating a category, passing null removes any existing target."
- S3-R63 (required): `SaveCategory.goal_target` ("too" = removes any existing target): "Passing 0 does too, except for a Credit Card Payment category's 'TBD' (Pay Off Balance by Date) target, where 0 is a valid amount because the card's balance sets it."
- S3-R64 (required): `SaveCategory.goal_target` (Credit Card Payment category 'TBD' target): "Use null to remove that target."
- S3-I300 (interface): `SaveCategory.goal_target_date`: `{"type": ["string", "null"], "format": "date"}`; required: no; nullable: yes; description: "The goal target date in ISO format (e.g. 2016-12-01). Not supported for categories paired to a loan account. When combined with a goal_frequency of 'monthly' or 'yearly', this is the date the recurring target is next due. Required for yearly targets, so it cannot be removed from one."
- S3-X22 (constraint): `SaveCategory.goal_target_date`: "Not supported for categories paired to a loan account."
- S3-R65 (required): `SaveCategory.goal_target_date`: "When combined with a goal_frequency of 'monthly' or 'yearly', this is the date the recurring target is next due."
- S3-X23 (constraint): `SaveCategory.goal_target_date`: "Required for yearly targets, so it cannot be removed from one."
- S3-I301 (interface): `SaveCategory.goal_needs_whole_amount`: `{"type": ["boolean", "null"]}`; required: no; nullable: yes; description: "Whether the goal requires the full target amount each period. Only supported for 'NEED' goals, and not supported for Credit Card Payment categories or categories paired to a loan account. When true, the goal is configured as 'Set aside another...'. When false, the goal is configured as 'Refill up to...'."
- S3-X24 (constraint): `SaveCategory.goal_needs_whole_amount`: "Only supported for 'NEED' goals, and not supported for Credit Card Payment categories or categories paired to a loan account."
- S3-D39 (definition): `SaveCategory.goal_needs_whole_amount`: "When true, the goal is configured as 'Set aside another...'."
- S3-D40 (definition): `SaveCategory.goal_needs_whole_amount`: "When false, the goal is configured as 'Refill up to...'."
- S3-I302 (interface): `SaveCategory.goal_frequency`: `{"type": "string", "enum": ["monthly", "weekly", "yearly"]}`; required: no; nullable: no; description: "When specified, configures a recurring 'NEED' target of goal_target that repeats at this frequency, replacing any existing target. Requires goal_target. 'yearly' also requires goal_target_date, the date the target is next due. 'monthly' accepts an optional goal_target_date, and 'weekly' cannot be combined with goal_target_date. Not supported for Credit Card Payment categories or categories paired to a loan account. Omit to leave an existing target's cadence unchanged."
- S3-R66 (required): `SaveCategory.goal_frequency` (enum monthly, weekly, yearly): "When specified, configures a recurring 'NEED' target of goal_target that repeats at this frequency, replacing any existing target."
- S3-X25 (constraint): `SaveCategory.goal_frequency`: "Requires goal_target."
- S3-X26 (constraint): `SaveCategory.goal_frequency`: "'yearly' also requires goal_target_date, the date the target is next due."
- S3-R67 (required): `SaveCategory.goal_frequency`: "'monthly' accepts an optional goal_target_date, and 'weekly' cannot be combined with goal_target_date."
- S3-X27 (constraint): `SaveCategory.goal_frequency`: "Not supported for Credit Card Payment categories or categories paired to a loan account."
- S3-R68 (required): `SaveCategory.goal_frequency`: "Omit to leave an existing target's cadence unchanged."
