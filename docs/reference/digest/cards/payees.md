# Payees and payee locations

Payee read, create, update, delete; transfer payees; payee locations.

Sources: `sources/S1.md`, `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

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

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-D6 (definition): Tag `Payees`: "The payees for a plan."
- S3-D7 (definition): Tag `Payees`: "Transfers between accounts are represented with special transfer payees; a payee with transfer_account_id set is the transfer payee for that account."
- S3-D8 (definition): Tag `Payee Locations`: "When you enter a transaction and specify a payee on the YNAB mobile apps, the GPS coordinates for that location are stored, with your permission, so that the next time you are in the same place (like the Grocery store) we can pre-populate nearby payees for you!"
- S3-D50 (definition): Tag `Payee Locations`: "It’s handy and saves you time."
- S3-D9 (definition): Tag `Payee Locations`: "This resource makes these locations available."
- S3-R6 (required): Tag `Payee Locations`: "Locations will not be available for all payees."
- S3-I22 (interface): `GET /plans/{plan_id}/payees`; operationId `getPayees`; tag `Payees`; summary "Get all payees"; description "Returns all payees"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `last_knowledge_of_server` (query, required: not set, `{"type": "integer", "format": "int64"}`, description S3-I6); requestBody: none; responses (application/json): 200 "The requested list of payees" -> `PayeesResponse`; 404 "No payees were found" -> `ErrorResponse`
- S3-I23 (interface): `POST /plans/{plan_id}/payees`; operationId `createPayee`; tag `Payees`; summary "Create a payee"; description "Creates a new payee"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); requestBody: required true, `application/json`, schema `PostPayeeWrapper`, description "The payee to create"; `x-codegen-request-body-name`: `data`; responses (application/json): 201 "The payee was successfully created" -> `SavePayeeResponse`; 400 "The request could not be understood due to malformed syntax or validation error(s)" -> `ErrorResponse`
- S3-I24 (interface): `GET /plans/{plan_id}/payees/{payee_id}`; operationId `getPayeeById`; tag `Payees`; summary "Get a payee"; description "Returns a single payee"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `payee_id` (path, required: true, `{"type": "string"}`, description "The id of the payee"); requestBody: none; responses (application/json): 200 "The requested payee" -> `PayeeResponse`; 404 "The payee was not found" -> `ErrorResponse`
- S3-I25 (interface): `PATCH /plans/{plan_id}/payees/{payee_id}`; operationId `updatePayee`; tag `Payees`; summary "Update a payee"; description "Update a payee"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `payee_id` (path, required: true, `{"type": "string"}`, description "The id of the payee"); requestBody: required true, `application/json`, schema `PatchPayeeWrapper`, description "The payee to update"; `x-codegen-request-body-name`: `data`; responses (application/json): 200 "The payee was successfully updated" -> `SavePayeeResponse`; 400 "The request could not be understood due to malformed syntax or validation error(s)" -> `ErrorResponse`
- S3-I26 (interface): `DELETE /plans/{plan_id}/payees/{payee_id}`; operationId `deletePayee`; tag `Payees`; summary "Delete a payee"; description "Deletes a payee.  Its transactions, scheduled transactions, rename rules and locations move to the replacement payee, or, without one, are left with no payee and its rename rules and locations are deleted.  Transfer payees and the Starting Balance and balance adjustment payees cannot be deleted."; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `payee_id` (path, required: true, `{"type": "string"}`, description "The id of the payee"); `replacement_payee_id` (query, required: false, `{"type": "string", "format": "uuid"}`, description "The id of the payee to move the deleted payee's transactions to.  It cannot be a transfer payee."); requestBody: none; responses (application/json): 200 "The payee was successfully deleted" -> `SavePayeeResponse`; 400 "The replacement payee is not valid" -> `ErrorResponse`; 404 "The payee was not found" -> `ErrorResponse`
- S3-R13 (required): `DELETE /plans/{plan_id}/payees/{payee_id}`: "Its transactions, scheduled transactions, rename rules and locations move to the replacement payee, or, without one, are left with no payee and its rename rules and locations are deleted."
- S3-X2 (constraint): `DELETE /plans/{plan_id}/payees/{payee_id}`: "Transfer payees and the Starting Balance and balance adjustment payees cannot be deleted."
- S3-X3 (constraint): Query parameter `replacement_payee_id` (the payee to move the deleted payee's transactions to): "It cannot be a transfer payee."; HTTP 400 response description: "The replacement payee is not valid"
- S3-I27 (interface): `GET /plans/{plan_id}/payee_locations`; operationId `getPayeeLocations`; tag `Payee Locations`; summary "Get all payee locations"; description "Returns all payee locations"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); requestBody: none; responses (application/json): 200 "The list of payee locations" -> `PayeeLocationsResponse`; 404 "No payees locations were found" -> `ErrorResponse`
- S3-I28 (interface): `GET /plans/{plan_id}/payee_locations/{payee_location_id}`; operationId `getPayeeLocationById`; tag `Payee Locations`; summary "Get a payee location"; description "Returns a single payee location"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `payee_location_id` (path, required: true, `{"type": "string"}`, description "id of payee location"); requestBody: none; responses (application/json): 200 "The payee location" -> `PayeeLocationResponse`; 404 "The payee location was not found" -> `ErrorResponse`
- S3-I29 (interface): `GET /plans/{plan_id}/payees/{payee_id}/payee_locations`; operationId `getPayeeLocationsByPayee`; tag `Payee Locations`; summary "Get all locations for a payee"; description "Returns all payee locations for a specified payee"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `payee_id` (path, required: true, `{"type": "string"}`, description "id of payee"); requestBody: none; responses (application/json): 200 "The list of requested payee locations" -> `PayeeLocationsResponse`; 404 "No payees locations were found" -> `ErrorResponse`
- S3-I192 (interface): Schema `PayeesResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.payees` `{"type": "array", "items": {"$ref": "Payee"}}` required; `data.server_knowledge` `{"type": "integer", "format": "int64"}` required "The knowledge of the server"
- S3-I193 (interface): Schema `PayeeResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.payee` `{"$ref": "Payee"}` required
- S3-I194 (interface): Schema `SavePayeeResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.payee` `{"$ref": "Payee"}` required; `data.server_knowledge` `{"type": "integer", "format": "int64"}` required "The knowledge of the server"
- S3-I195 (interface): Schema `Payee`: `{"type": "object"}`; required `["deleted", "id", "name", "hidden", "categorization", "default_category_id"]`; properties: id, name, transfer_account_id, deleted, hidden, categorization, default_category_id
- S3-I196 (interface): `Payee.id`: `{"type": "string", "format": "uuid"}`; required: yes; nullable: no; description: none
- S3-I197 (interface): `Payee.name`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I198 (interface): `Payee.transfer_account_id`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: "If a transfer payee, the `account_id` to which this payee transfers to"
- S3-D34 (definition): `Payee.transfer_account_id`: "If a transfer payee, the `account_id` to which this payee transfers to"
- S3-I199 (interface): `Payee.deleted`: `{"type": "boolean"}`; required: yes; nullable: no; description: "Whether or not the payee has been deleted.  Deleted payees will only be included in delta requests."
- S3-R35 (required): `Payee.deleted`: "Deleted payees will only be included in delta requests."
- S3-I200 (interface): `Payee.hidden`: `{"type": "boolean"}`; required: yes; nullable: no; description: "Whether or not the payee is hidden.  Hidden payees are not suggested when entering transactions."
- S3-R36 (required): `Payee.hidden`: "Hidden payees are not suggested when entering transactions."
- S3-I201 (interface): `Payee.categorization`: `{"$ref": "PayeeCategorization"}`; required: yes; nullable: no; description: none
- S3-I202 (interface): `Payee.default_category_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: yes; nullable: yes; description: "The category new transactions for this payee are assigned, or null if they are not auto-categorized.  It can change without the payee being included in a delta request, for example when that category is hidden or deleted."
- S3-R37 (required): `Payee.default_category_id`: "It can change without the payee being included in a delta request, for example when that category is hidden or deleted."
- S3-I203 (interface): Schema `PayeeCategorization`: `{"type": "string", "enum": ["history", "fixed", "none"]}`; description "How new transactions for this payee are categorized.  "history" uses the category from the payee's recent transactions, "fixed" always uses the category chosen for the payee, and "none" leaves them uncategorized."
- S3-D35 (definition): `PayeeCategorization` values: ""history" uses the category from the payee's recent transactions, "fixed" always uses the category chosen for the payee, and "none" leaves them uncategorized."
- S3-I204 (interface): Schema `PayeeLocationsResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.payee_locations` `{"type": "array", "items": {"$ref": "PayeeLocation"}}` required
- S3-I205 (interface): Schema `PayeeLocationResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.payee_location` `{"$ref": "PayeeLocation"}` required
- S3-I206 (interface): Schema `PayeeLocation`: `{"type": "object"}`; required `["deleted", "id", "latitude", "longitude", "payee_id"]`; properties: id, payee_id, latitude, longitude, deleted
- S3-I207 (interface): `PayeeLocation.id`: `{"type": "string", "format": "uuid"}`; required: yes; nullable: no; description: none
- S3-I208 (interface): `PayeeLocation.payee_id`: `{"type": "string", "format": "uuid"}`; required: yes; nullable: no; description: none
- S3-I209 (interface): `PayeeLocation.latitude`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I210 (interface): `PayeeLocation.longitude`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I211 (interface): `PayeeLocation.deleted`: `{"type": "boolean"}`; required: yes; nullable: no; description: "Whether or not the payee location has been deleted.  Deleted payee locations will only be included in delta requests."
- S3-R38 (required): `PayeeLocation.deleted`: "Deleted payee locations will only be included in delta requests."
- S3-I280 (interface): Schema `PostPayeeWrapper`: `{"type": "object"}`, required `["payee"]`; `payee` `{"$ref": "PostPayee"}` required
- S3-I281 (interface): Schema `PostPayee`: `{"type": "object"}`; required `["name"]`; properties: name
- S3-I282 (interface): `PostPayee.name`: `{"type": "string", "nullable": false, "maxLength": 500}`; required: yes; nullable: no; description: "The name of the payee.  It must not match another payee's name, ignoring case, or start with "Transfer : ", "Starting Balance", "Manual Balance Adjustment" or "Reconciliation Balance Adjustment"."
- S3-C18 (constant): `PostPayee.name`: `maxLength`: 500; `nullable: false`
- S3-X15 (constraint): `PostPayee.name`: "It must not match another payee's name, ignoring case, or start with "Transfer : ", "Starting Balance", "Manual Balance Adjustment" or "Reconciliation Balance Adjustment"."
- S3-I283 (interface): Schema `PatchPayeeWrapper`: `{"type": "object"}`, required `["payee"]`; `payee` `{"$ref": "SavePayee"}` required
- S3-I284 (interface): Schema `SavePayee`: `{"type": "object"}`; properties: name, hidden, categorization, default_category_id
- S3-I285 (interface): `SavePayee.name`: `{"type": "string", "nullable": false, "maxLength": 500}`; required: no; nullable: no; description: "The name of the payee.  It must not match another payee's name, ignoring case, or start with "Transfer : ", "Starting Balance", "Manual Balance Adjustment" or "Reconciliation Balance Adjustment". Transfer payees cannot be renamed."
- S3-C19 (constant): `SavePayee.name`: `maxLength`: 500; `nullable: false`
- S3-X16 (constraint): `SavePayee.name`: "It must not match another payee's name, ignoring case, or start with "Transfer : ", "Starting Balance", "Manual Balance Adjustment" or "Reconciliation Balance Adjustment"."
- S3-X17 (constraint): `SavePayee.name`: "Transfer payees cannot be renamed."
- S3-I286 (interface): `SavePayee.hidden`: `{"type": "boolean"}`; required: no; nullable: no; description: "Whether or not the payee is hidden.  Transfer payees cannot be hidden."
- S3-X18 (constraint): `SavePayee.hidden`: "Transfer payees cannot be hidden."
- S3-I287 (interface): `SavePayee.categorization`: `{"$ref": "PayeeCategorization"}`; required: no; nullable: no; description: none
- S3-I288 (interface): `SavePayee.default_category_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: "The category to always use.  Only used when categorization is "fixed", and required then unless the payee already has one.  It must be Ready to Assign or a visible category that is not a credit card payment category."
- S3-R59 (required): `SavePayee.default_category_id`: "Only used when categorization is "fixed", and required then unless the payee already has one."
- S3-X19 (constraint): `SavePayee.default_category_id`: "It must be Ready to Assign or a visible category that is not a credit card payment category."
