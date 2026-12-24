# Accounts

Account read and create.

Sources: `sources/S1.md`, `sources/S2.md`. Line format: item ID, kind, text (verbatim from the source digest).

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
