# Transactions: create, update, delete, import IDs

Write rules for transactions and splits; `import_id` format and matching.

Sources: `sources/S1.md`, `sources/S2.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K12: behaviour when both `transaction` and `transactions` are sent is undefined.
- K13: `SaveSubTransaction` and the `transactions` array item are collapsed in S2.

## Items

- S2-I56 (interface): `POST /plans/{plan_id}/transactions`; body fields `transaction` (no Type shown; child fields in S2-I57) and `transactions` (`Type: array object[]`); responses 201, 400, 409
- S2-I93 (interface): Body description: "The transaction or transactions to create."
- S2-R30 (required): To create a single transaction the client can specify a value for the `transaction` object, and to create multiple transactions the client can specify an array of transactions.
- S2-R17 (required): A body containing a `transaction` object creates a single transaction, and a body containing a `transactions` array creates multiple transactions.
- S2-X10 (constraint): It is expected that the client provides a value for only one of `transaction` and `transactions`.
- S2-X11 (constraint): Scheduled transactions (transactions with a future date) cannot be created on this endpoint.
- S2-I57 (interface): Transaction save fields: `account_id` (`Type: string`, `Format: uuid`), `amount` (`Type: integer`, `Format: int64`), `approved` (`Type: boolean`), `category_id` (`Type: string | null`, `Format: uuid`), `cleared` (`Type: TransactionClearedStatus`), `date` (`Type: string`, `Format: date`), `flag_color` (`Type: TransactionFlagColor`), `import_id` (`Type: string | null`), `memo` (`Type: string | null`), `payee_id` (`Type: string | null`, `Format: uuid`), `payee_name` (`Type: string | null`), `subtransactions` (`Type: array SaveSubTransaction[]`)
- S2-C5 (constant): `amount`: "The transaction amount in milliunits format."
- S2-X12 (constraint): Split transaction amounts cannot be changed, and if a different amount is supplied it will be ignored.
- S2-R18 (required): If `approved` is not supplied, the transaction will be unapproved by default.
- S2-R19 (required): To configure a split transaction, specify null for `category_id` and provide a `subtransactions` array as part of the transaction object.
- S2-X13 (constraint): If an existing transaction is a split, the `category_id` cannot be changed.
- S2-X14 (constraint): Credit Card Payment categories are not permitted as `category_id` and will be ignored if supplied.
- S2-I58 (interface): `cleared` (`TransactionClearedStatus`, "The cleared status of the transaction"): enum `cleared`, `uncleared`, `reconciled`
- S2-I59 (interface): `date`: "The transaction date in ISO format (e.g. 2016-12-01)."
- S2-X15 (constraint): Future dates (scheduled transactions) are not permitted for `date`.
- S2-X16 (constraint): Split transaction dates cannot be changed, and if a different date is supplied it will be ignored.
- S2-I60 (interface): `flag_color` (`TransactionFlagColor`, "The transaction flag"): enum `red`, `orange`, `yellow`, `green`, `blue`, `purple`, `null`
- S2-C6 (constant): `import_id` max length: 36
- S2-R20 (required): If `import_id` is specified, a new transaction will be assigned this `import_id` and considered "imported".
- S2-R21 (required): YNAB will attempt to match an imported transaction to an existing "user-entered" transaction on the same account, with the same amount, and with a date +/-10 days from the imported transaction date.
- S2-C7 (constant): Import match window: date +/-10 days from the imported transaction date
- S2-F1 (formula): `import_id = 'YNAB:[milliunit_amount]:[iso_date]:[occurrence]'`; milliunit_amount = transaction amount in milliunits (example: -$294.23 USD gives -294230); iso_date = transaction date (example 2015-12-30); occurrence = 1 for the first transaction on the same account with the same date and amount, 2 for the second; examples 'YNAB:-294230:2015-12-30:1', 'YNAB:-294230:2015-12-30:2'; used for transactions imported through File Based Import or Direct Import (not through the API)
- S2-R22 (required): Using a consistent `import_id` format will prevent duplicates through Direct Import and File Based Import.
- S2-R23 (required): If `import_id` is omitted or specified as null, the transaction will be treated as a "user-entered" transaction, eligible to be matched against transactions later being imported (via DI, FBI, or API).
- S2-C8 (constant): `memo` max length: 500
- S2-R24 (required): To create a transfer between two accounts, use the account transfer payee pointing to the target account; account transfer payees are specified as `transfer_payee_id` on the account resource.
- S2-C9 (constant): `payee_name` max length: 200
- S2-R25 (required): If a `payee_name` value is provided and `payee_id` has a null value, `payee_name` will be used to resolve the payee by either (1) a matching payee rename rule (only if `import_id` is also specified) or (2) a payee with the same name or (3) creation of a new payee.
- S1-R40 (required): Creating or updating transactions with an `import_id` renames `payee_name` using the payee rename rules of linked-account imports: starts-with and ends-with rules apply, a rule with blank text no longer matches every payee name, and an exact match wins over a contains match.
- S1-R41 (required): On creating or updating transactions, `payee_name` matches an existing payee regardless of case (`starbucks` uses existing `Starbucks`).
- S1-R42 (required): Updating a transaction on a loan account keeps its `debt_transaction_type` (e.g. `interest`, `escrow`) if it still fits the amount; previously updates reset it to `charge`, `credit` or `payment`.
- S2-I101 (interface): `subtransactions` (`Type: array SaveSubTransaction[]`): "An array of subtransactions to configure a transaction as a split."
- S2-X17 (constraint): Updating subtransactions on an existing split transaction is not supported and will return an error.
- S2-X18 (constraint): Splits are not allowed on tracking accounts or on transfers between on-budget accounts; a transfer to a tracking account can be a split.
- S2-I61 (interface): Subtransaction save fields (example): `amount` (1), `payee_id` (null), `payee_name` (null), `category_id` (null), `memo` (null)
- S2-I62 (interface): 201 `data` fields: `transaction_ids[]` (string), `transaction`, `transactions[]`, `duplicate_import_ids[]` (string), `server_knowledge` (1)
- S2-I63 (interface): `PATCH /plans/{plan_id}/transactions` "Updates multiple transactions, by id or import_id."; body `transactions` (`Type: array object[]`, `required`; array item fields collapsed in the snapshot), item fields from the Request Example: `id` (null), `import_id` (null) and the S2-I57 fields; 200 `data` with `transaction_ids[]`, `transaction`, `transactions[]`, `duplicate_import_ids[]`, `server_knowledge`; 400
- S2-I94 (interface): Body description: "The transactions to update." (later sentences are S2-R26, S2-R27, S2-X19, S2-X20)
- S2-R26 (required): Each transaction must have either an `id` or `import_id` specified; if `id` is specified as null, an `import_id` value can be provided to update the transaction(s) by its `import_id`.
- S2-R27 (required): If an `id` is specified, it will always be used for lookup.
- S2-X19 (constraint): You should not specify both `id` and `import_id`.
- S2-X20 (constraint): Updating an `import_id` on an existing transaction is not allowed; if an `import_id` is specified, it will only be used to lookup the transaction.
- S2-I65 (interface): `PUT /plans/{plan_id}/transactions/{transaction_id}` "Updates a single transaction"; body `transaction` (`required`) with the S2-I57 fields except `import_id`; 200 `data.transaction`, `data.server_knowledge`; 400
- S2-I96 (interface): Body description: "The transaction to update"
- S2-I66 (interface): `DELETE /plans/{plan_id}/transactions/{transaction_id}` "Deletes a transaction"; 200 `data.transaction`, `data.server_knowledge`; 404
- S1-X30 (constraint): `POST /plans/{plan_id}/transactions/import` (import transactions endpoint) is deprecated: "This endpoint is no longer needed because YNAB now automatically imports transactions on linked accounts.  Requests are still accepted for backwards compatibility but no import is performed and the response will always contain an empty list of transaction ids."
- S1-I77 (interface): `GET budgets/{budget_id}/transactions/{transaction_id}` no longer returns a `transaction_ids` object; `POST /budgets/:{budget_id}/transactions` and `PATCH /budgets/{budget_id}/transactions` responses include `transaction_ids`.
