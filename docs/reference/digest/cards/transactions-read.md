# Transactions: read

Transaction list and single reads; filters; response shapes.

Sources: `sources/S1.md`, `sources/S2.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K10: `month` on S2-I70 has no `Format: date`.
- K11: `since_date` default is not stated for month transactions (S2-I70).

## Items

- S2-D8 (definition): Split transaction: a transaction represented with subtransactions; transfers between accounts are represented with transfer payees.
- S2-C3 (constant): Transaction amounts are specified in milliunits format.
- S2-R16 (required): The five transaction list operations return transactions excluding any pending transactions.
- S2-I50 (interface): Query `since_date`: `Type: string`, `Format: date`; "If specified, only transactions on or after this date will be included. The date should be ISO formatted (e.g. 2016-12-30)."
- S2-C4 (constant): `since_date` "Defaults to one year ago when not specified." (this sentence is absent on Get plan month transactions)
- S1-C22 (constant): Plan, account, category and payee transaction listings: `since_date` defaults to one year ago when not specified; pass an explicit `since_date` to retrieve older transactions.
- S2-I51 (interface): Query `until_date`: `Type: string`, `Format: date`; "If specified, only transactions on or before this date will be included. The date should be ISO formatted (e.g. 2016-12-30)."
- S1-I67 (interface): `until_date` query parameter on plan, account, category, payee and month transaction listings: only transactions on or before this date are included.
- S2-I52 (interface): Query `type`: `Type: string`, enum `uncategorized`, `unapproved`; "If specified, only transactions of the specified type will be included. "uncategorized" and "unapproved" are currently supported."
- S2-I53 (interface): `GET /plans/{plan_id}/transactions` "Returns plan transactions, excluding any pending transactions"; query `since_date`, `until_date`, `type`, `last_knowledge_of_server`; 200 `data.transactions[]`, `data.server_knowledge`; 400; 404
- S2-I54 (interface): Transaction fields: `id` ("string"), `date` ("2026-12-24"), `amount` (1), `memo` (null), `cleared` ("cleared"), `approved` (true), `flag_color` ("red"), `flag_name` (null), `account_id` (uuid), `payee_id` (null), "[Additional Properties Truncated]", `amount_formatted` (string), `amount_currency` (1), `account_name` (string), `payee_name` (null), `category_name` (null), `subtransactions[]`
- S2-I55 (interface): Subtransaction fields: `id` ("string"), `transaction_id` ("string"), `amount` (1), `memo` (null), `payee_id` (null), `payee_name` (null), `category_id` (null), `category_name` (null), `transfer_account_id` (null), `transfer_transaction_id` (null), "[Additional Properties Truncated]", `amount_formatted` (string), `amount_currency` (1)
- S2-I64 (interface): `GET /plans/{plan_id}/transactions/{transaction_id}` "Returns a single transaction"; path `transaction_id` (`Type: string`, `required`); 200 `data.transaction`, `data.server_knowledge`; 404
- S2-I95 (interface): Path parameter `transaction_id`: `Type: string`, `required`; "The id of the transaction"
- S2-I67 (interface): `GET /plans/{plan_id}/accounts/{account_id}/transactions` "Returns all transactions for a specified account, excluding any pending transactions"; path `account_id` (`Type: string`, `required`); query `since_date`, `until_date`, `type`, `last_knowledge_of_server`; 200 `data.transactions[]`, `data.server_knowledge`; 404
- S2-I68 (interface): `GET /plans/{plan_id}/categories/{category_id}/transactions` "Returns all transactions for a specified category, excluding any pending transactions"; query `since_date`, `until_date`, `type`, `last_knowledge_of_server`; 200 `data.transactions[]` (example items carry `type` ("transaction"), `parent_transaction_id` (null), `account_name`, `payee_name`, `category_name` in place of `subtransactions[]`), `data.server_knowledge`; 404
- S2-I69 (interface): `GET /plans/{plan_id}/payees/{payee_id}/transactions` "Returns all transactions for a specified payee, excluding any pending transactions"; query `since_date`, `until_date`, `type`, `last_knowledge_of_server`; 200 `data.transactions[]` (same item shape as S2-I68), `data.server_knowledge`; 404
- S2-I70 (interface): `GET /plans/{plan_id}/months/{month}/transactions` "Returns all transactions for a specified month, excluding any pending transactions"; path `month` (`Type: string`, no `Format`, `required`); query `since_date`, `until_date`, `type`, `last_knowledge_of_server`; 200 `data.transactions[]`, `data.server_knowledge`; 404
- S1-I80 (interface): `GET /plans/{plan_id}/months/{month}/transactions` returns transactions for a specific month.
- S1-I85 (interface): `flag_name` added to all `transaction` and `scheduled_transaction` responses.
- S1-I77 (interface): `GET budgets/{budget_id}/transactions/{transaction_id}` no longer returns a `transaction_ids` object; `POST /budgets/:{budget_id}/transactions` and `PATCH /budgets/{budget_id}/transactions` responses include `transaction_ids`.
