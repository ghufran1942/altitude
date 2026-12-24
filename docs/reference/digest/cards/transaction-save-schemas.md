# Transaction save schemas

Field-level schema of transaction request bodies (`ExistingTransaction`, `NewTransaction`, `SaveTransactionWithIdOrImportId`, `SaveTransactionWithOptionalFields`). Operations and wrappers: `transactions-write.md`; `SaveSubTransaction`: `subtransactions.md`.

Sources: `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K13: resolved by S3; the `transactions` array items are `NewTransaction` (S3-I218) and `SaveTransactionWithIdOrImportId` (S3-I221).
- K20: `SaveTransactionWithIdOrImportId.id` has no `uuid` format.

## Items from S2 (also on `transactions-write.md`)

- S2-I57 (interface): Transaction save fields: `account_id` (`Type: string`, `Format: uuid`), `amount` (`Type: integer`, `Format: int64`), `approved` (`Type: boolean`), `category_id` (`Type: string | null`, `Format: uuid`), `cleared` (`Type: TransactionClearedStatus`), `date` (`Type: string`, `Format: date`), `flag_color` (`Type: TransactionFlagColor`), `import_id` (`Type: string | null`), `memo` (`Type: string | null`), `payee_id` (`Type: string | null`, `Format: uuid`), `payee_name` (`Type: string | null`), `subtransactions` (`Type: array SaveSubTransaction[]`)
- S2-I59 (interface): `date`: "The transaction date in ISO format (e.g. 2016-12-01)."

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-I217 (interface): Schema `ExistingTransaction`: `{"allOf": [{"type": "object"}, {"$ref": "SaveTransactionWithOptionalFields"}]}`
- S3-I218 (interface): Schema `NewTransaction`: `{"allOf": [{"$ref": "SaveTransactionWithOptionalFields"}, {"type": "object"}]}`; allOf[1] properties: import_id
- S3-I219 (interface): `NewTransaction.import_id`: `{"maxLength": 36, "type": ["string", "null"]}`; required: no; nullable: yes; description: "If specified, a new transaction will be assigned this `import_id` and considered "imported".  We will also attempt to match this imported transaction to an existing "user-entered" transaction on the same account, with the same amount, and with a date +/-10 days from the imported transaction date.<br><br>Transactions imported through File Based Import or Direct Import (not through the API) are assigned an import_id in the format: 'YNAB:[milliunit_amount]:[iso_date]:[occurrence]'. For example, a transaction dated 2015-12-30 in the amount of -$294.23 USD would have an import_id of 'YNAB:-294230:2015-12-30:1'.  If a second transaction on the same account was imported and had the same date and same amount, its import_id would be 'YNAB:-294230:2015-12-30:2'.  Using a consistent format will prevent duplicates through Direct Import and File Based Import.<br><br>If import_id is omitted or specified as null, the transaction will be treated as a "user-entered" transaction. As such, it will be eligible to be matched against transactions later being imported (via DI, FBI, or API)."
- S3-C9 (constant): `NewTransaction.import_id`: `maxLength`: 36 (`type: ["string", "null"]`)
- S3-R39 (required): `NewTransaction.import_id`: "If specified, a new transaction will be assigned this `import_id` and considered "imported"."
- S3-R40 (required): `NewTransaction.import_id`: "We will also attempt to match this imported transaction to an existing "user-entered" transaction on the same account, with the same amount, and with a date +/-10 days from the imported transaction date."
- S3-C10 (constant): `NewTransaction.import_id`: "We will also attempt to match this imported transaction to an existing "user-entered" transaction on the same account, with the same amount, and with a date +/-10 days from the imported transaction date."
- S3-I220 (interface): `NewTransaction.import_id` format (milliunit_amount = transaction amount, -294230 for -$294.23 USD in the example; iso_date = transaction date, 2015-12-30 in the example; occurrence = 1 for the first, 2 for a second transaction on the same account with the same date and amount, per the examples): "Transactions imported through File Based Import or Direct Import (not through the API) are assigned an import_id in the format: 'YNAB:[milliunit_amount]:[iso_date]:[occurrence]'."
- S3-C11 (constant): `NewTransaction.import_id` example: "For example, a transaction dated 2015-12-30 in the amount of -$294.23 USD would have an import_id of 'YNAB:-294230:2015-12-30:1'."
- S3-C12 (constant): `NewTransaction.import_id` example: "If a second transaction on the same account was imported and had the same date and same amount, its import_id would be 'YNAB:-294230:2015-12-30:2'."
- S3-R41 (required): `NewTransaction.import_id`: "Using a consistent format will prevent duplicates through Direct Import and File Based Import."
- S3-R42 (required): `NewTransaction.import_id`: "If import_id is omitted or specified as null, the transaction will be treated as a "user-entered" transaction."
- S3-R43 (required): `NewTransaction.import_id` null (user-entered): "As such, it will be eligible to be matched against transactions later being imported (via DI, FBI, or API)."
- S3-I221 (interface): Schema `SaveTransactionWithIdOrImportId`: `{"allOf": [{"type": "object"}, {"$ref": "SaveTransactionWithOptionalFields"}]}`; allOf[0] properties: id, import_id
- S3-I222 (interface): `SaveTransactionWithIdOrImportId.id`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: "If specified, this id will be used to lookup a transaction by its `id` for the purpose of updating the transaction itself. If not specified, an `import_id` should be supplied."
- S3-R44 (required): `SaveTransactionWithIdOrImportId.id` (lookup by `id` for update): "If not specified, an `import_id` should be supplied."
- S3-I223 (interface): `SaveTransactionWithIdOrImportId.import_id`: `{"maxLength": 36, "type": ["string", "null"]}`; required: no; nullable: yes; description: "If specified, this id will be used to lookup a transaction by its `import_id` for the purpose of updating the transaction itself. If not specified, an `id` should be supplied.  You may not provide both an `id` and an `import_id` and updating an `import_id` on an existing transaction is not allowed."
- S3-R78 (required): `SaveTransactionWithIdOrImportId.import_id` (lookup by `import_id` for update): "If not specified, an `id` should be supplied."
- S3-C13 (constant): `SaveTransactionWithIdOrImportId.import_id`: `maxLength`: 36
- S3-X8 (constraint): `SaveTransactionWithIdOrImportId.import_id`: "You may not provide both an `id` and an `import_id` and updating an `import_id` on an existing transaction is not allowed."
- S3-I224 (interface): Schema `SaveTransactionWithOptionalFields`: `{"type": "object"}`; properties: account_id, date, amount, payee_id, payee_name, category_id, memo, cleared, approved, flag_color, subtransactions
- S3-I225 (interface): `SaveTransactionWithOptionalFields.account_id`: `{"type": "string", "format": "uuid"}`; required: no; nullable: no; description: none
- S3-I226 (interface): `SaveTransactionWithOptionalFields.date`: `{"type": "string", "format": "date"}`; required: no; nullable: no; description: "The transaction date in ISO format (e.g. 2016-12-01).  Future dates (scheduled transactions) are not permitted.  Split transaction dates cannot be changed and if a different date is supplied it will be ignored."
- S3-X9 (constraint): `SaveTransactionWithOptionalFields.date`: "Future dates (scheduled transactions) are not permitted."
- S3-R45 (required): `SaveTransactionWithOptionalFields.date`: "Split transaction dates cannot be changed and if a different date is supplied it will be ignored."
- S3-I227 (interface): `SaveTransactionWithOptionalFields.amount`: `{"type": "integer", "format": "int64"}`; required: no; nullable: no; description: "The transaction amount in milliunits format.  Split transaction amounts cannot be changed and if a different amount is supplied it will be ignored."
- S3-R46 (required): `SaveTransactionWithOptionalFields.amount`: "Split transaction amounts cannot be changed and if a different amount is supplied it will be ignored."
- S3-I228 (interface): `SaveTransactionWithOptionalFields.payee_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: "The payee for the transaction.  To create a transfer between two accounts, use the account transfer payee pointing to the target account.  Account transfer payees are specified as `transfer_payee_id` on the account resource."
- S3-R47 (required): `SaveTransactionWithOptionalFields.payee_id`: "To create a transfer between two accounts, use the account transfer payee pointing to the target account."
- S3-I229 (interface): `SaveTransactionWithOptionalFields.payee_id`: "Account transfer payees are specified as `transfer_payee_id` on the account resource."
- S3-I230 (interface): `SaveTransactionWithOptionalFields.payee_name`: `{"maxLength": 200, "type": ["string", "null"]}`; required: no; nullable: yes; description: "The payee name.  If a `payee_name` value is provided and `payee_id` has a null value, the `payee_name` value will be used to resolve the payee by either (1) a matching payee rename rule (only if `import_id` is also specified) or (2) a payee with the same name or (3) creation of a new payee."
- S3-C14 (constant): `SaveTransactionWithOptionalFields.payee_name`: `maxLength`: 200
- S3-R48 (required): `SaveTransactionWithOptionalFields.payee_name`: "If a `payee_name` value is provided and `payee_id` has a null value, the `payee_name` value will be used to resolve the payee by either (1) a matching payee rename rule (only if `import_id` is also specified) or (2) a payee with the same name or (3) creation of a new payee."
- S3-I231 (interface): `SaveTransactionWithOptionalFields.category_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: "The category for the transaction.  To configure a split transaction, you can specify null for `category_id` and provide a `subtransactions` array as part of the transaction object.  If an existing transaction is a split, the `category_id` cannot be changed.  Credit Card Payment categories are not permitted and will be ignored if supplied."
- S3-R49 (required): `SaveTransactionWithOptionalFields.category_id`: "To configure a split transaction, you can specify null for `category_id` and provide a `subtransactions` array as part of the transaction object."
- S3-X10 (constraint): `SaveTransactionWithOptionalFields.category_id`: "If an existing transaction is a split, the `category_id` cannot be changed."
- S3-X11 (constraint): `SaveTransactionWithOptionalFields.category_id`: "Credit Card Payment categories are not permitted and will be ignored if supplied."
- S3-I232 (interface): `SaveTransactionWithOptionalFields.memo`: `{"maxLength": 500, "type": ["string", "null"]}`; required: no; nullable: yes; description: none
- S3-C15 (constant): `SaveTransactionWithOptionalFields.memo`: `maxLength`: 500
- S3-I233 (interface): `SaveTransactionWithOptionalFields.cleared`: `{"$ref": "TransactionClearedStatus"}`; required: no; nullable: no; description: none
- S3-I234 (interface): `SaveTransactionWithOptionalFields.approved`: `{"type": "boolean"}`; required: no; nullable: no; description: "Whether or not the transaction is approved.  If not supplied, transaction will be unapproved by default."
- S3-R50 (required): `SaveTransactionWithOptionalFields.approved`: "If not supplied, transaction will be unapproved by default."
- S3-I235 (interface): `SaveTransactionWithOptionalFields.flag_color`: `{"$ref": "TransactionFlagColor"}`; required: no; nullable: yes (by $ref); description: none
- S3-I236 (interface): `SaveTransactionWithOptionalFields.subtransactions`: `{"type": "array", "items": {"$ref": "SaveSubTransaction"}}`; required: no; nullable: no; description: "An array of subtransactions to configure a transaction as a split. Updating `subtransactions` on an existing split transaction is not supported and will return an error.  Splits are not allowed on tracking accounts or on transfers between on-budget accounts; a transfer to a tracking account can be a split."
- S3-X12 (constraint): `SaveTransactionWithOptionalFields.subtransactions`: "Updating `subtransactions` on an existing split transaction is not supported and will return an error."
- S3-X13 (constraint): `SaveTransactionWithOptionalFields.subtransactions`: "Splits are not allowed on tracking accounts or on transfers between on-budget accounts; a transfer to a tracking account can be a split."
