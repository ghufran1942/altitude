# Subtransactions (split transactions)

Subtransaction read schema and save schema. Split write rules: `transactions-write.md`; parent transaction schema: `transaction-schemas.md`.

Sources: `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K13: resolved by S3; `SaveSubTransaction` is S3-I237 to S3-I242.
- K20: subtransaction `id`, `transaction_id` and `transfer_transaction_id` have no `uuid` format.

## Items from S2 (also on `transactions-read.md` and `transactions-write.md`)

- S2-D8 (definition): Split transaction: a transaction represented with subtransactions; transfers between accounts are represented with transfer payees.
- S2-I55 (interface): Subtransaction fields: `id` ("string"), `transaction_id` ("string"), `amount` (1), `memo` (null), `payee_id` (null), `payee_name` (null), `category_id` (null), `category_name` (null), `transfer_account_id` (null), `transfer_transaction_id` (null), "[Additional Properties Truncated]", `amount_formatted` (string), `amount_currency` (1)
- S2-R19 (required): To configure a split transaction, specify null for `category_id` and provide a `subtransactions` array as part of the transaction object.
- S2-X13 (constraint): If an existing transaction is a split, the `category_id` cannot be changed.
- S2-X12 (constraint): Split transaction amounts cannot be changed, and if a different amount is supplied it will be ignored.
- S2-X16 (constraint): Split transaction dates cannot be changed, and if a different date is supplied it will be ignored.
- S2-I101 (interface): `subtransactions` (`Type: array SaveSubTransaction[]`): "An array of subtransactions to configure a transaction as a split."
- S2-X17 (constraint): Updating subtransactions on an existing split transaction is not supported and will return an error.
- S2-X18 (constraint): Splits are not allowed on tracking accounts or on transfers between on-budget accounts; a transfer to a tracking account can be a split.
- S2-I61 (interface): Subtransaction save fields (example): `amount` (1), `payee_id` (null), `payee_name` (null), `category_id` (null), `memo` (null)

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-I237 (interface): Schema `SaveSubTransaction`: `{"type": "object"}`; required `["amount"]`; properties: amount, payee_id, payee_name, category_id, memo
- S3-I238 (interface): `SaveSubTransaction.amount`: `{"type": "integer", "format": "int64"}`; required: yes; nullable: no; description: "The subtransaction amount in milliunits format."
- S3-I239 (interface): `SaveSubTransaction.payee_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: "The payee for the subtransaction."
- S3-I240 (interface): `SaveSubTransaction.payee_name`: `{"maxLength": 200, "type": ["string", "null"]}`; required: no; nullable: yes; description: "The payee name.  If a `payee_name` value is provided and `payee_id` has a null value, the `payee_name` value will be used to resolve the payee by either (1) a matching payee rename rule (only if import_id is also specified on parent transaction) or (2) a payee with the same name or (3) creation of a new payee."
- S3-C16 (constant): `SaveSubTransaction.payee_name`: `maxLength`: 200
- S3-R51 (required): `SaveSubTransaction.payee_name`: "If a `payee_name` value is provided and `payee_id` has a null value, the `payee_name` value will be used to resolve the payee by either (1) a matching payee rename rule (only if import_id is also specified on parent transaction) or (2) a payee with the same name or (3) creation of a new payee."
- S3-I241 (interface): `SaveSubTransaction.category_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: "The category for the subtransaction.  Credit Card Payment categories are not permitted and will be ignored if supplied."
- S3-X14 (constraint): `SaveSubTransaction.category_id`: "Credit Card Payment categories are not permitted and will be ignored if supplied."
- S3-I242 (interface): `SaveSubTransaction.memo`: `{"maxLength": 500, "type": ["string", "null"]}`; required: no; nullable: yes; description: none
- S3-C17 (constant): `SaveSubTransaction.memo`: `maxLength`: 500
- S3-I311 (interface): Schema `SubTransactionBase`: `{"type": "object"}`; required `["amount", "deleted", "id", "transaction_id"]`; properties: id, transaction_id, amount, memo, payee_id, payee_name, category_id, category_name, transfer_account_id, transfer_transaction_id, deleted
- S3-I312 (interface): `SubTransactionBase.id`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I313 (interface): `SubTransactionBase.transaction_id`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I314 (interface): `SubTransactionBase.amount`: `{"type": "integer", "format": "int64"}`; required: yes; nullable: no; description: "The subtransaction amount in milliunits format"
- S3-I315 (interface): `SubTransactionBase.memo`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: none
- S3-I316 (interface): `SubTransactionBase.payee_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: none
- S3-I317 (interface): `SubTransactionBase.payee_name`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: none
- S3-I318 (interface): `SubTransactionBase.category_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: none
- S3-I319 (interface): `SubTransactionBase.category_name`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: none
- S3-I320 (interface): `SubTransactionBase.transfer_account_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: "If a transfer, the account_id which the subtransaction transfers to"
- S3-D41 (definition): `SubTransactionBase.transfer_account_id`: "If a transfer, the account_id which the subtransaction transfers to"
- S3-I321 (interface): `SubTransactionBase.transfer_transaction_id`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: "If a transfer, the id of transaction on the other side of the transfer"
- S3-D42 (definition): `SubTransactionBase.transfer_transaction_id`: "If a transfer, the id of transaction on the other side of the transfer"
- S3-I322 (interface): `SubTransactionBase.deleted`: `{"type": "boolean"}`; required: yes; nullable: no; description: "Whether or not the subtransaction has been deleted.  Deleted subtransactions will only be included in delta requests."
- S3-R70 (required): `SubTransactionBase.deleted`: "Deleted subtransactions will only be included in delta requests."
- S3-I323 (interface): Schema `SubTransaction`: `{"allOf": [{"$ref": "SubTransactionBase"}, {"type": "object"}]}`; allOf[1] properties: amount_formatted, amount_currency
- S3-I324 (interface): `SubTransaction.amount_formatted`: `{"type": "string"}`; required: no; nullable: no; description: "The subtransaction amount formatted in the plan's currency format"
- S3-I325 (interface): `SubTransaction.amount_currency`: `{"type": "number", "format": "double"}`; required: no; nullable: no; description: "The subtransaction amount as a decimal currency amount"
