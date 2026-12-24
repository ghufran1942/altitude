# Scheduled transactions

Scheduled transaction read and write.

Sources: `sources/S1.md`, `sources/S2.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K16: `frequency` values are not enumerated (only "never" shown).

## Items

- S2-D9 (definition): Scheduled transaction: an upcoming or recurring transaction that has not yet been entered into an account; each has a `frequency` along with the first and next dates it will occur (`date_first` and `date_next`).
- S2-I71 (interface): `GET /plans/{plan_id}/scheduled_transactions` "Returns all scheduled transactions"; query `last_knowledge_of_server`; 200 `data.scheduled_transactions[]`, `data.server_knowledge`; 404
- S2-I72 (interface): Scheduled transaction fields: `id` (uuid), `date_first` ("2026-12-24"), `date_next` ("2026-12-24"), `frequency` ("never"), `amount` (1), `memo` (null), `flag_color` ("red"), `flag_name` (null), `account_id` (uuid), `payee_id` (null), "[Additional Properties Truncated]", `amount_formatted`, `amount_currency`, `account_name`, `payee_name`, `category_name`, `subtransactions[]`
- S2-I73 (interface): Scheduled subtransaction fields: `id` (uuid), `scheduled_transaction_id` (uuid), `amount` (1), `memo`, `payee_id`, `payee_name`, `category_id`, `category_name`, `transfer_account_id` (all null in example), `deleted` (true), `amount_formatted` (string), `amount_currency` (1)
- S2-I74 (interface): `POST /plans/{plan_id}/scheduled_transactions` "Creates a single scheduled transaction (a transaction with a future date)."; body `scheduled_transaction` (`Type: SaveScheduledTransaction`, `required`), example fields `account_id`, `date`, `amount`, `payee_id`, `payee_name`, `category_id`, `memo`, `flag_color`, `frequency` ("never"); 201 `data.scheduled_transaction` (no `server_knowledge`); 400
- S2-I97 (interface): Body description: "The scheduled transaction to create"
- S2-I75 (interface): `GET /plans/{plan_id}/scheduled_transactions/{scheduled_transaction_id}` "Returns a single scheduled transaction"; path `scheduled_transaction_id` (`Type: string`, `required`); 200 `data.scheduled_transaction`; 404
- S2-I98 (interface): Path parameter `scheduled_transaction_id`: `Type: string`, `required`; "The id of the scheduled transaction"
- S2-I76 (interface): `PUT /plans/{plan_id}/scheduled_transactions/{scheduled_transaction_id}` "Updates a single scheduled transaction"; body `scheduled_transaction` (`Type: SaveScheduledTransaction`, `required`); 200 `data.scheduled_transaction`; 400
- S2-I99 (interface): Body description: "The scheduled transaction to update"
- S2-I77 (interface): `DELETE /plans/{plan_id}/scheduled_transactions/{scheduled_transaction_id}` "Deletes a scheduled transaction"; 200 `data.scheduled_transaction`; 404
- S1-I81 (interface): `POST /plans/{plan_id}/scheduled_transactions` creates scheduled transactions.
- S1-I78 (interface): `PUT` and `DELETE` `/plans/{plan_id}/scheduled_transactions/{scheduled_transaction_id}` added; scheduled transaction `subtransactions` include `payee_name` and `category_name`; category `goal_target` can be updated via `PATCH /plans/{plan_id}/categories/{category_id}`.
- S2-X11 (constraint): Scheduled transactions (transactions with a future date) cannot be created on this endpoint.
