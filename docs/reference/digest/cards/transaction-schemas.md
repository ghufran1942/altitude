# Transaction read schemas

Field-level schema of transactions returned by the API (`TransactionSummaryBase`, `TransactionSummary`, `TransactionDetail`, `HybridTransaction`) and the flag and cleared enums. Operations: `transactions-read.md`; subtransactions: `subtransactions.md`.

Sources: `sources/S1.md`, `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K20: transaction `id`, `transfer_transaction_id`, `matched_transaction_id` and `parent_transaction_id` have no `uuid` format.
- K21: `HybridTransaction.category_name` is not nullable; `TransactionDetail.category_name` is nullable.

## Items from S1 and S2 (also on `transactions-read.md` and `transactions-write.md`)

- S2-I54 (interface): Transaction fields: `id` ("string"), `date` ("2026-12-24"), `amount` (1), `memo` (null), `cleared` ("cleared"), `approved` (true), `flag_color` ("red"), `flag_name` (null), `account_id` (uuid), `payee_id` (null), "[Additional Properties Truncated]", `amount_formatted` (string), `amount_currency` (1), `account_name` (string), `payee_name` (null), `category_name` (null), `subtransactions[]`
- S1-I85 (interface): `flag_name` added to all `transaction` and `scheduled_transaction` responses.
- S2-I58 (interface): `cleared` (`TransactionClearedStatus`, "The cleared status of the transaction"): enum `cleared`, `uncleared`, `reconciled`
- S2-I60 (interface): `flag_color` (`TransactionFlagColor`, "The transaction flag"): enum `red`, `orange`, `yellow`, `green`, `blue`, `purple`, `null`

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-I245 (interface): Schema `TransactionSummaryBase`: `{"type": "object"}`; required `["account_id", "amount", "approved", "cleared", "date", "deleted", "id"]`; properties: id, date, amount, memo, cleared, approved, flag_color, flag_name, account_id, payee_id, category_id, transfer_account_id, transfer_transaction_id, matched_transaction_id, import_id, import_payee_name, import_payee_name_original, debt_transaction_type, deleted
- S3-I246 (interface): `TransactionSummaryBase.id`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I247 (interface): `TransactionSummaryBase.date`: `{"type": "string", "format": "date"}`; required: yes; nullable: no; description: "The transaction date in ISO format (e.g. 2016-12-01)"
- S3-I248 (interface): `TransactionSummaryBase.amount`: `{"type": "integer", "format": "int64"}`; required: yes; nullable: no; description: "The transaction amount in milliunits format"
- S3-I249 (interface): `TransactionSummaryBase.memo`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: none
- S3-I250 (interface): `TransactionSummaryBase.cleared`: `{"$ref": "TransactionClearedStatus"}`; required: yes; nullable: no; description: none
- S3-I251 (interface): `TransactionSummaryBase.approved`: `{"type": "boolean"}`; required: yes; nullable: no; description: "Whether or not the transaction is approved"
- S3-I252 (interface): `TransactionSummaryBase.flag_color`: `{"$ref": "TransactionFlagColor"}`; required: no; nullable: yes (by $ref); description: none
- S3-I253 (interface): `TransactionSummaryBase.flag_name`: `{"$ref": "TransactionFlagName"}`; required: no; nullable: yes (by $ref); description: none
- S3-I254 (interface): `TransactionSummaryBase.account_id`: `{"type": "string", "format": "uuid"}`; required: yes; nullable: no; description: none
- S3-I255 (interface): `TransactionSummaryBase.payee_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: none
- S3-I256 (interface): `TransactionSummaryBase.category_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: none
- S3-I257 (interface): `TransactionSummaryBase.transfer_account_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: "If a transfer transaction, the account to which it transfers"
- S3-D36 (definition): `TransactionSummaryBase.transfer_account_id`: "If a transfer transaction, the account to which it transfers"
- S3-I258 (interface): `TransactionSummaryBase.transfer_transaction_id`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: "If a transfer transaction, the id of transaction on the other side of the transfer"
- S3-D37 (definition): `TransactionSummaryBase.transfer_transaction_id`: "If a transfer transaction, the id of transaction on the other side of the transfer"
- S3-I259 (interface): `TransactionSummaryBase.matched_transaction_id`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: "If transaction is matched, the id of the matched transaction"
- S3-D38 (definition): `TransactionSummaryBase.matched_transaction_id`: "If transaction is matched, the id of the matched transaction"
- S3-I260 (interface): `TransactionSummaryBase.import_id`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: "If the transaction was imported, this field is a unique (by account) import identifier.  If this transaction was imported through File Based Import or Direct Import and not through the API, the import_id will have the format: 'YNAB:[milliunit_amount]:[iso_date]:[occurrence]'.  For example, a transaction dated 2015-12-30 in the amount of -$294.23 USD would have an import_id of 'YNAB:-294230:2015-12-30:1'.  If a second transaction on the same account was imported and had the same date and same amount, its import_id would be 'YNAB:-294230:2015-12-30:2'."
- S3-R53 (required): `TransactionSummaryBase.import_id`: "If the transaction was imported, this field is a unique (by account) import identifier."
- S3-I261 (interface): `TransactionSummaryBase.import_id` (milliunit_amount = transaction amount, -294230 for -$294.23 USD in the example; iso_date = transaction date, 2015-12-30 in the example; occurrence = 1 for the first, 2 for a second transaction on the same account with the same date and amount, per the examples): "If this transaction was imported through File Based Import or Direct Import and not through the API, the import_id will have the format: 'YNAB:[milliunit_amount]:[iso_date]:[occurrence]'."
- S3-I262 (interface): `TransactionSummaryBase.import_payee_name`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: "If the transaction was imported, the payee name that was used when importing and before applying any payee rename rules"
- S3-I263 (interface): `TransactionSummaryBase.import_payee_name_original`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: "If the transaction was imported, the original payee name as it appeared on the statement"
- S3-I264 (interface): `TransactionSummaryBase.debt_transaction_type`: `{"type": ["string", "null"], "enum": ["payment", "refund", "fee", "interest", "escrow", "balanceAdjustment", "credit", "charge", null]}`; required: no; nullable: yes; description: "If the transaction is a debt/loan account transaction, the type of transaction"
- S3-I265 (interface): `TransactionSummaryBase.deleted`: `{"type": "boolean"}`; required: yes; nullable: no; description: "Whether or not the transaction has been deleted.  Deleted transactions will only be included in delta requests."
- S3-R54 (required): `TransactionSummaryBase.deleted`: "Deleted transactions will only be included in delta requests."
- S3-I266 (interface): Schema `TransactionSummary`: `{"allOf": [{"$ref": "TransactionSummaryBase"}, {"type": "object"}]}`; allOf[1] properties: amount_formatted, amount_currency
- S3-I267 (interface): `TransactionSummary.amount_formatted`: `{"type": "string"}`; required: no; nullable: no; description: "The transaction amount formatted in the plan's currency format"
- S3-I268 (interface): `TransactionSummary.amount_currency`: `{"type": "number", "format": "double"}`; required: no; nullable: no; description: "The transaction amount as a decimal currency amount"
- S3-I269 (interface): Schema `TransactionDetail`: `{"allOf": [{"$ref": "TransactionSummary"}, {"type": "object"}]}`; allOf[1] required `["account_name", "subtransactions"]`; allOf[1] properties: account_name, payee_name, category_name, subtransactions
- S3-I270 (interface): `TransactionDetail.account_name`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I271 (interface): `TransactionDetail.payee_name`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: none
- S3-I272 (interface): `TransactionDetail.category_name`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: "The name of the category.  If a split transaction, this will be 'Split'."
- S3-R55 (required): `TransactionDetail.category_name`: "If a split transaction, this will be 'Split'."
- S3-I273 (interface): `TransactionDetail.subtransactions`: `{"type": "array", "items": {"$ref": "SubTransaction"}}`; required: yes; nullable: no; description: "If a split transaction, the subtransactions."
- S3-R56 (required): `TransactionDetail.subtransactions` (required array of `SubTransaction`): "If a split transaction, the subtransactions."
- S3-I274 (interface): Schema `HybridTransaction`: `{"allOf": [{"$ref": "TransactionSummary"}, {"type": "object"}]}`; allOf[1] required `["account_name", "type"]`; allOf[1] properties: type, parent_transaction_id, account_name, payee_name, category_name
- S3-I275 (interface): `HybridTransaction.type`: `{"type": "string", "enum": ["transaction", "subtransaction"]}`; required: yes; nullable: no; description: "Whether the hybrid transaction represents a regular transaction or a subtransaction"
- S3-I276 (interface): `HybridTransaction.parent_transaction_id`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: "For subtransaction types, this is the id of the parent transaction.  For transaction types, this id will be always be null."
- S3-R57 (required): `HybridTransaction.parent_transaction_id`: "For subtransaction types, this is the id of the parent transaction.  For transaction types, this id will be always be null."
- S3-I277 (interface): `HybridTransaction.account_name`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I278 (interface): `HybridTransaction.payee_name`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: none
- S3-I279 (interface): `HybridTransaction.category_name`: `{"type": "string"}`; required: no; nullable: no; description: "The name of the category.  If a split transaction, this will be 'Split'."
- S3-R58 (required): `HybridTransaction.category_name` (`type: "string"`, not nullable): "If a split transaction, this will be 'Split'."
- S3-I400 (interface): Schema `TransactionFlagColor`: `{"type": ["string", "null"], "enum": ["red", "orange", "yellow", "green", "blue", "purple", "", null]}`; description "The transaction flag"
- S3-I401 (interface): Schema `TransactionFlagName`: `{"type": ["string", "null"]}`; description "The customized name of a transaction flag"
- S3-I402 (interface): Schema `TransactionClearedStatus`: `{"type": "string", "enum": ["cleared", "uncleared", "reconciled"]}`; description "The cleared status of the transaction"
