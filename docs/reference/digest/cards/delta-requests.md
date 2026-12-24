# Delta requests and server knowledge

Incremental sync with `server_knowledge` and `last_knowledge_of_server`.

Sources: `sources/S1.md`, `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K14: S1-I37 and S1-I75 list money movements as delta resources; S2-I46 and S2-I48 show no query parameters; S3-I32 to S3-I35 have no `last_knowledge_of_server` either.
- K19: `HybridTransactionsResponse.data.server_knowledge` is optional (S3-I213); other list responses require it.

## Items

- S1-R16 (required): Using Delta Requests, where supported, is highly recommended.
- S1-R20 (required): Delta requests are recommended: consumers parse less data, updates are more efficient and server load decreases.
- S1-I37 (interface): Resources that support delta requests: `GET /plans/{plan_id}`, `GET /plans/{plan_id}/accounts`, `GET /plans/{plan_id}/categories`, `GET /plans/{plan_id}/money_movements`, `GET /plans/{plan_id}/money_movement_groups`, `GET /plans/{plan_id}/months`, `GET /plans/{plan_id}/payees`, `GET /plans/{plan_id}/scheduled_transactions`, `GET /plans/{plan_id}/transactions`.
- S1-I38 (interface): Delta resources return a `server_knowledge` number in `data`; pass it as query parameter `last_knowledge_of_server` (e.g. `/plans/{plan_id}?last_knowledge_of_server=100`) to get only the entities that have changed since the last request.
- S1-I39 (interface): Example: first response `{"data": {"server_knowledge": 100, "plan": {"id": "16da87a0-66c7-442f-8216-a3daf9cb82a8", ...}}}`; after one account rename, delta response `{"data": {"server_knowledge": 101, "plan": {..., "accounts": [{"id": "ea0c0ace-1a8c-4692-9e1d-0a21fe67f10a", "name": "Renamed Checking Account", "type": "Checking", "on_budget": true, "closed": false, "note": null, "balance": 20000}], ...}}}`.
- S2-I13 (interface): Query parameter `last_knowledge_of_server`: `Type: integer`, `Format: int64`; "The starting server knowledge."
- S2-R4 (required): If `last_knowledge_of_server` is provided, only entities that have changed since `last_knowledge_of_server` will be included.
- S2-I14 (interface): Operations that accept `last_knowledge_of_server`: `GET /plans/{plan_id}`, `/plans/{plan_id}/accounts`, `/plans/{plan_id}/categories`, `/plans/{plan_id}/payees`, `/plans/{plan_id}/months`, `/plans/{plan_id}/transactions`, `/plans/{plan_id}/accounts/{account_id}/transactions`, `/plans/{plan_id}/categories/{category_id}/transactions`, `/plans/{plan_id}/payees/{payee_id}/transactions`, `/plans/{plan_id}/months/{month}/transactions`, `/plans/{plan_id}/scheduled_transactions`
- S2-I15 (interface): Responses whose `data` contains `server_knowledge` (example 1): every operation in S2-I14, plus Create a category, Update a category, Update a category for a specific month, Create a category group, Update a category group, Create a payee, Update a payee, Delete a payee, all four Money Movements operations, Create transactions, Update multiple transactions, Get a transaction, Update a transaction, Delete a transaction. Not present in: Get user, Get all plans, Get plan settings, Create an account, Get an account, Get a category, Get a category for a specific plan month, Get a payee, all Payee Locations operations, Get a plan month, and the four single scheduled-transaction operations
- S1-I84 (interface): `server_knowledge` removed from single category responses (`GET budgets/{budget_id}/months/{month}/categories/{category_id}`, `GET budgets/{budget_id}/categories/{category_id}`); these endpoints do not support delta requests.
- S1-I75 (interface): `GET /plans/{plan_id}/money_movements` and `GET /plans/{plan_id}/money_movement_groups` added, supporting Delta Requests; all `budget_id` parameter names changed to `plan_id`.
- S1-X27 (constraint): `PATCH` payee accepts `hidden`, `categorization`, `default_category_id`; `default_category_id` is used only with `categorization` `fixed` and must be Ready to Assign or a visible non-credit-card-payment category; transfer payees cannot be hidden or recategorized; deleted payees can no longer be updated, even with `last_knowledge_of_server`.

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-I6 (interface): Parameter `last_knowledge_of_server` (in: query) description: "The starting server knowledge.  If provided, only entities that have changed since `last_knowledge_of_server` will be included."; the same description is on 11 operations: `GET /plans/{plan_id}`, `GET /plans/{plan_id}/accounts`, `GET /plans/{plan_id}/categories`, `GET /plans/{plan_id}/payees`, `GET /plans/{plan_id}/months`, `GET /plans/{plan_id}/transactions`, `GET /plans/{plan_id}/accounts/{account_id}/transactions`, `GET /plans/{plan_id}/categories/{category_id}/transactions`, `GET /plans/{plan_id}/payees/{payee_id}/transactions`, `GET /plans/{plan_id}/months/{month}/transactions`, `GET /plans/{plan_id}/scheduled_transactions`
- S3-R8 (required): `last_knowledge_of_server` (int64; the starting server knowledge): "If provided, only entities that have changed since `last_knowledge_of_server` will be included."
