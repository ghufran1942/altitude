# Accounts

Account read and create.

Sources: `sources/S1.md`, `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

## Items

- S2-D2 (definition): Account: every transaction belongs to an account, and an account is either "on budget", where its activity is categorized and planned, or a tracking account, where only its balance is tracked (see the `on_budget` flag).
- S2-I17 (interface): `GET /plans/{plan_id}/accounts` "Returns all accounts"; query `last_knowledge_of_server`; 200 `data.accounts[]`, `data.server_knowledge`; 404
- S2-I18 (interface): Account fields: `id` (uuid), `name` (string), `type` ("checking"), `on_budget` (true), `closed` (true), `note` (null), `balance` (1), `cleared_balance` (1), `uncleared_balance` (1), `transfer_payee_id` (null), `direct_import_linked` (true), `direct_import_in_error` (true), `last_reconciled_at` (null), `debt_original_balance` (null), `debt_interest_rates` (null), `debt_minimum_payments` (null), `debt_escrow_amounts` (null), `deleted` (true), `balance_formatted` (string), `balance_currency` (1), `cleared_balance_formatted` (string), `cleared_balance_currency` (1), `uncleared_balance_formatted` (string), `uncleared_balance_currency` (1)
- S2-I19 (interface): `POST /plans/{plan_id}/accounts` "Creates a new account"; body `account` (`Type: SaveAccount`, `required`), example `{"account": {"name": "", "type": "checking", "balance": 1}}`; 201 `data.account`; 400
- S2-I79 (interface): Body description: "The account to create."
- S2-I20 (interface): `GET /plans/{plan_id}/accounts/{account_id}` "Returns a single account"; path `account_id` (`Type: string`, `Format: uuid`, `required`); 200 `data.account`; 404
- S2-I80 (interface): Path parameter `account_id` description: "The id of the account"
- S1-I71 (interface): `POST /plans/{plan_id}/accounts` account types: `checking`, `savings`, `cash`, `creditCard` (v1.80), `otherAsset`, `otherLiability` (v1.82).
- S1-C23 (constant): Account field `debt_original_balance` is deprecated and always `null` in responses.

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-D3 (definition): Tag `Accounts`: "The accounts for a plan."
- S3-D4 (definition): Tag `Accounts`: "Every transaction belongs to an account, and an account is either "on budget", where its activity is categorized and planned, or a tracking account, where only its balance is tracked (see the on_budget flag)."
- S3-I9 (interface): `GET /plans/{plan_id}/accounts`; operationId `getAccounts`; tag `Accounts`; summary "Get all accounts"; description "Returns all accounts"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `last_knowledge_of_server` (query, required: not set, `{"type": "integer", "format": "int64"}`, description S3-I6); requestBody: none; responses (application/json): 200 "The list of requested accounts" -> `AccountsResponse`; 404 "No accounts were found" -> `ErrorResponse`
- S3-I10 (interface): Parameter `plan_id` (in: path) description: "The id of the plan ("last-used" can be used to specify the last used plan and "default" can be used if default plan selection is enabled (see: https://api.ynab.com/#oauth-default-plan)"; the same description is on 3 operations: `POST /plans/{plan_id}/accounts`, `POST /plans/{plan_id}/categories`, `POST /plans/{plan_id}/category_groups`
- S3-I11 (interface): `POST /plans/{plan_id}/accounts`; operationId `createAccount`; tag `Accounts`; summary "Create an account"; description "Creates a new account"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I10); requestBody: required true, `application/json`, schema `PostAccountWrapper`, description "The account to create."; `x-codegen-request-body-name`: `data`; responses (application/json): 201 "The account was successfully created" -> `AccountResponse`; 400 "The request could not be understood due to malformed syntax or validation error(s)." -> `ErrorResponse`
- S3-I12 (interface): `GET /plans/{plan_id}/accounts/{account_id}`; operationId `getAccountById`; tag `Accounts`; summary "Get an account"; description "Returns a single account"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `account_id` (path, required: true, `{"type": "string", "format": "uuid"}`, description "The id of the account"); requestBody: none; responses (application/json): 200 "The requested account" -> `AccountResponse`; 404 "The requested account was not found" -> `ErrorResponse`
- S3-I101 (interface): Schema `AccountsResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.accounts` `{"type": "array", "items": {"$ref": "Account"}}` required; `data.server_knowledge` `{"type": "integer", "format": "int64"}` required "The knowledge of the server"
- S3-I102 (interface): Schema `AccountResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.account` `{"$ref": "Account"}` required
- S3-I103 (interface): Schema `AccountBase`: `{"type": "object"}`; required `["balance", "cleared_balance", "closed", "deleted", "id", "name", "on_budget", "transfer_payee_id", "type", "uncleared_balance"]`; properties: id, name, type, on_budget, closed, note, balance, cleared_balance, uncleared_balance, transfer_payee_id, direct_import_linked, direct_import_in_error, last_reconciled_at, debt_original_balance, debt_interest_rates, debt_minimum_payments, debt_escrow_amounts, deleted
- S3-I104 (interface): `AccountBase.id`: `{"type": "string", "format": "uuid"}`; required: yes; nullable: no; description: none
- S3-I105 (interface): `AccountBase.name`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I106 (interface): `AccountBase.type`: `{"$ref": "AccountType"}`; required: yes; nullable: no; description: none
- S3-I107 (interface): `AccountBase.on_budget`: `{"type": "boolean"}`; required: yes; nullable: no; description: "Whether this account is "on budget" or not"
- S3-I108 (interface): `AccountBase.closed`: `{"type": "boolean"}`; required: yes; nullable: no; description: "Whether this account is closed or not"
- S3-I109 (interface): `AccountBase.note`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: none
- S3-I110 (interface): `AccountBase.balance`: `{"type": "integer", "format": "int64"}`; required: yes; nullable: no; description: "The current available balance of the account in milliunits format"
- S3-I111 (interface): `AccountBase.cleared_balance`: `{"type": "integer", "format": "int64"}`; required: yes; nullable: no; description: "The current cleared balance of the account in milliunits format"
- S3-I112 (interface): `AccountBase.uncleared_balance`: `{"type": "integer", "format": "int64"}`; required: yes; nullable: no; description: "The current uncleared balance of the account in milliunits format"
- S3-I113 (interface): `AccountBase.transfer_payee_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: yes; nullable: yes; description: "The payee id which should be used when transferring to this account"
- S3-D19 (definition): `AccountBase.transfer_payee_id`: "The payee id which should be used when transferring to this account"
- S3-I114 (interface): `AccountBase.direct_import_linked`: `{"type": "boolean"}`; required: no; nullable: no; description: "Whether or not the account is linked to a financial institution for automatic transaction import."
- S3-I115 (interface): `AccountBase.direct_import_in_error`: `{"type": "boolean"}`; required: no; nullable: no; description: "If an account linked to a financial institution (direct_import_linked=true) and the linked connection is not in a healthy state, this will be true."
- S3-D20 (definition): `AccountBase.direct_import_in_error`: "If an account linked to a financial institution (direct_import_linked=true) and the linked connection is not in a healthy state, this will be true."
- S3-I116 (interface): `AccountBase.last_reconciled_at`: `{"type": ["string", "null"], "format": "date-time"}`; required: no; nullable: yes; description: "A date/time specifying when the account was last reconciled."
- S3-I117 (interface): `AccountBase.debt_original_balance`: `{"type": ["integer", "null"], "format": "int64"}`; required: no; nullable: yes; description: "This field is deprecated and will always be null."
- S3-R24 (required): `AccountBase.debt_original_balance`: "This field is deprecated and will always be null."
- S3-I118 (interface): `AccountBase.debt_interest_rates`: `{"$ref": "LoanAccountPeriodicValue"}`; required: no; nullable: yes (by $ref); description: none
- S3-I119 (interface): `AccountBase.debt_minimum_payments`: `{"$ref": "LoanAccountPeriodicValue"}`; required: no; nullable: yes (by $ref); description: none
- S3-I120 (interface): `AccountBase.debt_escrow_amounts`: `{"$ref": "LoanAccountPeriodicValue"}`; required: no; nullable: yes (by $ref); description: none
- S3-I121 (interface): `AccountBase.deleted`: `{"type": "boolean"}`; required: yes; nullable: no; description: "Whether or not the account has been deleted.  Deleted accounts will only be included in delta requests."
- S3-R25 (required): `AccountBase.deleted`: "Deleted accounts will only be included in delta requests."
- S3-I122 (interface): Schema `Account`: `{"allOf": [{"$ref": "AccountBase"}, {"type": "object"}]}`; allOf[1] properties: balance_formatted, balance_currency, cleared_balance_formatted, cleared_balance_currency, uncleared_balance_formatted, uncleared_balance_currency
- S3-I123 (interface): `Account.balance_formatted`: `{"type": "string"}`; required: no; nullable: no; description: "The current available balance of the account formatted in the plan's currency format"
- S3-I124 (interface): `Account.balance_currency`: `{"type": "number", "format": "double"}`; required: no; nullable: no; description: "The current available balance of the account as a decimal currency amount"
- S3-I125 (interface): `Account.cleared_balance_formatted`: `{"type": "string"}`; required: no; nullable: no; description: "The current cleared balance of the account formatted in the plan's currency format"
- S3-I126 (interface): `Account.cleared_balance_currency`: `{"type": "number", "format": "double"}`; required: no; nullable: no; description: "The current cleared balance of the account as a decimal currency amount"
- S3-I127 (interface): `Account.uncleared_balance_formatted`: `{"type": "string"}`; required: no; nullable: no; description: "The current uncleared balance of the account formatted in the plan's currency format"
- S3-I128 (interface): `Account.uncleared_balance_currency`: `{"type": "number", "format": "double"}`; required: no; nullable: no; description: "The current uncleared balance of the account as a decimal currency amount"
- S3-I129 (interface): Schema `PostAccountWrapper`: `{"type": "object"}`, required `["account"]`; `account` `{"$ref": "SaveAccount"}` required
- S3-I130 (interface): Schema `SaveAccount`: `{"type": "object"}`; required `["balance", "name", "type"]`; properties: name, type, balance
- S3-I131 (interface): `SaveAccount.name`: `{"type": "string"}`; required: yes; nullable: no; description: "The name of the account"
- S3-I132 (interface): `SaveAccount.type`: `{"$ref": "SaveAccountType"}`; required: yes; nullable: no; description: none
- S3-I133 (interface): `SaveAccount.balance`: `{"type": "integer", "format": "int64"}`; required: yes; nullable: no; description: "The current balance of the account in milliunits format"
- S3-I134 (interface): Schema `LoanAccountPeriodicValue`: `{"type": ["object", "null"], "additionalProperties": {"type": "integer", "format": "int64"}}`
- S3-I135 (interface): Schema `SaveAccountType`: `{"type": "string", "enum": ["checking", "savings", "cash", "creditCard", "otherAsset", "otherLiability"]}`; description "The type of account to create or update"
- S3-I136 (interface): Schema `AccountType`: `{"type": "string", "enum": ["checking", "savings", "cash", "creditCard", "lineOfCredit", "otherAsset", "otherLiability", "mortgage", "autoLoan", "studentLoan", "personalLoan", "medicalDebt", "otherDebt"]}`; description "The type of account"
