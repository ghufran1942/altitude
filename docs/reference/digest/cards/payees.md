# Payees and payee locations

Payee read, create, update, delete; transfer payees; payee locations.

Sources: `sources/S1.md`, `sources/S2.md`. Line format: item ID, kind, text (verbatim from the source digest).

## Items

- S2-D4 (definition): Transfer payee: transfers between accounts are represented with special transfer payees; a payee with `transfer_account_id` set is the transfer payee for that account.
- S2-I35 (interface): `GET /plans/{plan_id}/payees` "Returns all payees"; query `last_knowledge_of_server`; 200 `data.payees[]`, `data.server_knowledge`; 404
- S2-I36 (interface): Payee fields: `id` (uuid), `name` (string), `transfer_account_id` (null), `deleted` (true), `hidden` (true), `categorization` ("history"), `default_category_id` (null)
- S2-I37 (interface): `POST /plans/{plan_id}/payees` "Creates a new payee"; body `payee` (`Type: PostPayee`, `required`), example `{"payee": {"name": ""}}`; 201 `data.payee`, `data.server_knowledge`; 400
- S2-I88 (interface): Body description: "The payee to create"
- S2-I38 (interface): `GET /plans/{plan_id}/payees/{payee_id}` "Returns a single payee"; path `payee_id` (`Type: string`, `required`); 200 `data.payee`; 404
- S2-I89 (interface): Path parameter `payee_id`: `Type: string`, `required`; "The id of the payee"
- S2-I39 (interface): `PATCH /plans/{plan_id}/payees/{payee_id}`; body `payee` (`Type: SavePayee`, `required`), example `{"payee": {"name": "", "hidden": true, "categorization": "history", "default_category_id": null}}`; 200 `data.payee`, `data.server_knowledge`; 400
- S2-I90 (interface): Body description: "The payee to update"
- S2-I40 (interface): `DELETE /plans/{plan_id}/payees/{payee_id}`; query `replacement_payee_id` (`Type: string`, `Format: uuid`): "The id of the payee to move the deleted payee's transactions to."; 200 `data.payee`, `data.server_knowledge`; 400; 404
- S2-R15 (required): Deleting a payee moves its transactions, scheduled transactions, rename rules and locations to the replacement payee, or, without one, leaves them with no payee and deletes its rename rules and locations.
- S2-X8 (constraint): Transfer payees and the Starting Balance and balance adjustment payees cannot be deleted.
- S2-X9 (constraint): `replacement_payee_id` cannot be a transfer payee.
- S1-I63 (interface): `DELETE /plans/{plan_id}/payees/{payee_id}` deletes a payee; `replacement_payee_id` moves its transactions, scheduled transactions, rename rules and locations to another payee; without it they are left with no payee.
- S1-X26 (constraint): Transfer payees and the Starting Balance and balance adjustment payees cannot be deleted.
- S1-X24 (constraint): Creating or updating payees rejects a `name` that another payee already has (ignoring case) or that starts with `Transfer : `, `Starting Balance`, `Manual Balance Adjustment` or `Reconciliation Balance Adjustment`; only a `name` that changes is checked.
- S1-X25 (constraint): Updating a transfer payee's `name` is rejected.
- S1-I64 (interface): Payees include `hidden`, `categorization` and `default_category_id`; `categorization` = `history` (new transactions use the category from the payee's recent transactions), `fixed` (always a category chosen for the payee) or `none` (not auto-categorized); `default_category_id` = category new transactions are assigned, or `null`.
- S1-X27 (constraint): `PATCH` payee accepts `hidden`, `categorization`, `default_category_id`; `default_category_id` is used only with `categorization` `fixed` and must be Ready to Assign or a visible non-credit-card-payment category; transfer payees cannot be hidden or recategorized; deleted payees can no longer be updated, even with `last_knowledge_of_server`.
- S1-I72 (interface): `POST /plans/{plan_id}/payees` creates payees.
- S1-I83 (interface): `PATCH /plans/{plan_id}/payees/{payee_id}` updates a payee's name.
- S2-D5 (definition): Payee location: the GPS coordinates stored, with the user's permission, when a transaction with a payee is entered on the YNAB mobile apps; locations will not be available for all payees.
- S2-R29 (required): The stored GPS coordinates let YNAB pre-populate nearby payees the next time the user is in the same place (like the Grocery store), and this resource makes these locations available.
- S2-I41 (interface): `GET /plans/{plan_id}/payee_locations` "Returns all payee locations"; no query parameters; 200 `data.payee_locations[]` with fields `id` (uuid), `payee_id` (uuid), `latitude` (string), `longitude` (string), `deleted` (true); no `server_knowledge`; 404
- S2-I42 (interface): `GET /plans/{plan_id}/payee_locations/{payee_location_id}`; path `payee_location_id` (`Type: string`, `required`); 200 `data.payee_location`; 404
- S2-I91 (interface): Path parameter `payee_location_id` description: "id of payee location"
- S2-I43 (interface): `GET /plans/{plan_id}/payees/{payee_id}/payee_locations` "Returns all payee locations for a specified payee"; 200 `data.payee_locations[]`; 404
- S2-I92 (interface): Path parameter `payee_id`: `Type: string`, `required`; "id of payee"
