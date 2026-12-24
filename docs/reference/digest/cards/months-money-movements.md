# Plan months and money movements

Month summaries (Ready to Assign, Age of Money) and money movements.

Sources: `sources/S1.md`, `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K14: delta support for money movements is not consistent between S1 and S2; S3 agrees with S2 (S3-I32 to S3-I35).

## Items

- S2-D6 (definition): Plan month: each plan contains one or more months, which is where Ready to Assign, Age of Money and category (assigned / activity / available) amounts are available.
- S2-I44 (interface): `GET /plans/{plan_id}/months` "Returns all plan months"; query `last_knowledge_of_server`; 200 `data.months[]` with fields `month` ("2026-12-24"), `note` (null), `income` (1), `budgeted` (1), `activity` (1), `to_be_budgeted` (1), `age_of_money` (null), `deleted` (true), `income_formatted`, `income_currency`, `budgeted_formatted`, `budgeted_currency`, `activity_formatted`, `activity_currency`, `to_be_budgeted_formatted`, `to_be_budgeted_currency`; plus `data.server_knowledge`; 404
- S2-I45 (interface): `GET /plans/{plan_id}/months/{month}` "Returns a single plan month"; 200 `data.month` with the S2-I44 month fields plus `categories[]`; no `server_knowledge`; 404
- S2-I30 (interface): Path parameter `month`: `Type: string`, `Format: date`, `required`; "The plan month in ISO format (e.g. 2016-12-01) ("current" can also be used to specify the current calendar month (UTC))"
- S2-D7 (definition): Money movement: a record of money moved between two categories, or between a category and Ready to Assign, within a plan month; movements performed together as a single action are linked by a money movement group.
- S2-I46 (interface): `GET /plans/{plan_id}/money_movements` "Returns all money movements"; no query parameters; 200 `data.money_movements[]` with fields `id` (uuid), `month` (null), `moved_at` (null), `note` (null), `money_movement_group_id` (null), `performed_by_user_id` (null), `from_category_id` (null), `to_category_id` (null), `amount` (1), `amount_formatted` (string), `amount_currency` (1); plus `data.server_knowledge`; 404
- S2-I47 (interface): `GET /plans/{plan_id}/months/{month}/money_movements` "Returns all money movements for a specific month"; 200 `data.money_movements[]`, `data.server_knowledge`; 404
- S2-I48 (interface): `GET /plans/{plan_id}/money_movement_groups` "Returns all money movement groups"; no query parameters; 200 `data.money_movement_groups[]` with fields `id` (uuid), `group_created_at` ("2026-12-24T02:20:01.866Z"), `month` ("2026-12-24"), `note` (null), `performed_by_user_id` (null); plus `data.server_knowledge`; 404
- S2-I49 (interface): `GET /plans/{plan_id}/months/{month}/money_movement_groups` "Returns all money movement groups for a specific month"; 200 `data.money_movement_groups[]`, `data.server_knowledge`; 404
- S1-I75 (interface): `GET /plans/{plan_id}/money_movements` and `GET /plans/{plan_id}/money_movement_groups` added, supporting Delta Requests; all `budget_id` parameter names changed to `plan_id`.

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-D10 (definition): Tag `Months`: "Each plan contains one or more months, which is where Ready to Assign, Age of Money and category (assigned / activity / available) amounts are available."
- S3-D11 (definition): Tag `Money Movements`: "Money movements record money moved between two categories, or between a category and Ready to Assign, within a plan month."
- S3-D12 (definition): Tag `Money Movements`: "Movements performed together as a single action are linked by a money movement group."
- S3-I30 (interface): `GET /plans/{plan_id}/months`; operationId `getPlanMonths`; tag `Months`; summary "Get all plan months"; description "Returns all plan months"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `last_knowledge_of_server` (query, required: not set, `{"type": "integer", "format": "int64"}`, description S3-I6); requestBody: none; responses (application/json): 200 "The list of plan months" -> `MonthSummariesResponse`; 404 "No plan months were found" -> `ErrorResponse`
- S3-I31 (interface): `GET /plans/{plan_id}/months/{month}`; operationId `getPlanMonth`; tag `Months`; summary "Get a plan month"; description "Returns a single plan month"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `month` (path, required: true, `{"type": "string", "format": "date"}`, description S3-I17); requestBody: none; responses (application/json): 200 "The plan month detail" -> `MonthDetailResponse`; 404 "The plan month was not found" -> `ErrorResponse`
- S3-I32 (interface): `GET /plans/{plan_id}/money_movements`; operationId `getMoneyMovements`; tag `Money Movements`; summary "Get all money movements"; description "Returns all money movements"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); requestBody: none; responses (application/json): 200 "The list of requested money movements" -> `MoneyMovementsResponse`; 404 "No money movements were found" -> `ErrorResponse`
- S3-I33 (interface): `GET /plans/{plan_id}/months/{month}/money_movements`; operationId `getMoneyMovementsByMonth`; tag `Money Movements`; summary "Get money movements for a plan month"; description "Returns all money movements for a specific month"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `month` (path, required: true, `{"type": "string", "format": "date"}`, description S3-I17); requestBody: none; responses (application/json): 200 "The list of requested money movements" -> `MoneyMovementsResponse`; 404 "No money movements were found" -> `ErrorResponse`
- S3-I34 (interface): `GET /plans/{plan_id}/money_movement_groups`; operationId `getMoneyMovementGroups`; tag `Money Movements`; summary "Get all money movement groups"; description "Returns all money movement groups"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); requestBody: none; responses (application/json): 200 "The list of requested money movement groups" -> `MoneyMovementGroupsResponse`; 404 "No money movement groups were found" -> `ErrorResponse`
- S3-I35 (interface): `GET /plans/{plan_id}/months/{month}/money_movement_groups`; operationId `getMoneyMovementGroupsByMonth`; tag `Money Movements`; summary "Get money movement groups for a plan month"; description "Returns all money movement groups for a specific month"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `month` (path, required: true, `{"type": "string", "format": "date"}`, description S3-I17); requestBody: none; responses (application/json): 200 "The list of requested money movement groups" -> `MoneyMovementGroupsResponse`; 404 "No money movement groups were found" -> `ErrorResponse`
- S3-I376 (interface): Schema `MonthSummariesResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.months` `{"type": "array", "items": {"$ref": "MonthSummary"}}` required; `data.server_knowledge` `{"type": "integer", "format": "int64"}` required "The knowledge of the server"
- S3-I377 (interface): Schema `MonthDetailResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.month` `{"$ref": "MonthDetail"}` required
- S3-I378 (interface): Schema `MonthSummaryBase`: `{"type": "object"}`; required `["activity", "budgeted", "deleted", "income", "month", "to_be_budgeted"]`; properties: month, note, income, budgeted, activity, to_be_budgeted, age_of_money, deleted
- S3-I379 (interface): `MonthSummaryBase.month`: `{"type": "string", "format": "date"}`; required: yes; nullable: no; description: none
- S3-I380 (interface): `MonthSummaryBase.note`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: none
- S3-I381 (interface): `MonthSummaryBase.income`: `{"type": "integer", "format": "int64"}`; required: yes; nullable: no; description: "The total amount of transactions categorized to 'Inflow: Ready to Assign' in the month"
- S3-D44 (definition): `MonthSummaryBase.income`: "The total amount of transactions categorized to 'Inflow: Ready to Assign' in the month"
- S3-I382 (interface): `MonthSummaryBase.budgeted`: `{"type": "integer", "format": "int64"}`; required: yes; nullable: no; description: "The total amount assigned (budgeted) in the month"
- S3-D45 (definition): `MonthSummaryBase.budgeted`: "The total amount assigned (budgeted) in the month"
- S3-I383 (interface): `MonthSummaryBase.activity`: `{"type": "integer", "format": "int64"}`; required: yes; nullable: no; description: "The total amount of transactions in the month, excluding those categorized to 'Inflow: Ready to Assign'"
- S3-D46 (definition): `MonthSummaryBase.activity`: "The total amount of transactions in the month, excluding those categorized to 'Inflow: Ready to Assign'"
- S3-I384 (interface): `MonthSummaryBase.to_be_budgeted`: `{"type": "integer", "format": "int64"}`; required: yes; nullable: no; description: "The available amount for 'Ready to Assign'"
- S3-D47 (definition): `MonthSummaryBase.to_be_budgeted`: "The available amount for 'Ready to Assign'"
- S3-I385 (interface): `MonthSummaryBase.age_of_money`: `{"type": ["integer", "null"], "format": "int32"}`; required: no; nullable: yes; description: "The Age of Money as of the month"
- S3-I386 (interface): `MonthSummaryBase.deleted`: `{"type": "boolean"}`; required: yes; nullable: no; description: "Whether or not the month has been deleted.  Deleted months will only be included in delta requests."
- S3-R76 (required): `MonthSummaryBase.deleted`: "Deleted months will only be included in delta requests."
- S3-I387 (interface): Schema `MonthSummary`: `{"allOf": [{"$ref": "MonthSummaryBase"}, {"type": "object"}]}`; allOf[1] properties: income_formatted, income_currency, budgeted_formatted, budgeted_currency, activity_formatted, activity_currency, to_be_budgeted_formatted, to_be_budgeted_currency
- S3-I388 (interface): `MonthSummary.income_formatted`: `{"type": "string"}`; required: no; nullable: no; description: "The total income formatted in the plan's currency format"
- S3-I389 (interface): `MonthSummary.income_currency`: `{"type": "number", "format": "double"}`; required: no; nullable: no; description: "The total income as a decimal currency amount"
- S3-I390 (interface): `MonthSummary.budgeted_formatted`: `{"type": "string"}`; required: no; nullable: no; description: "The total amount assigned formatted in the plan's currency format"
- S3-I391 (interface): `MonthSummary.budgeted_currency`: `{"type": "number", "format": "double"}`; required: no; nullable: no; description: "The total amount assigned as a decimal currency amount"
- S3-I392 (interface): `MonthSummary.activity_formatted`: `{"type": "string"}`; required: no; nullable: no; description: "The total activity amount formatted in the plan's currency format"
- S3-I393 (interface): `MonthSummary.activity_currency`: `{"type": "number", "format": "double"}`; required: no; nullable: no; description: "The total activity amount as a decimal currency amount"
- S3-I394 (interface): `MonthSummary.to_be_budgeted_formatted`: `{"type": "string"}`; required: no; nullable: no; description: "The available amount for 'Ready to Assign' formatted in the plan's currency format"
- S3-I395 (interface): `MonthSummary.to_be_budgeted_currency`: `{"type": "number", "format": "double"}`; required: no; nullable: no; description: "The available amount for 'Ready to Assign' as a decimal currency amount"
- S3-I396 (interface): Schema `MonthDetailBase`: `{"allOf": [{"$ref": "MonthSummaryBase"}, {"type": "object"}]}`; allOf[1] required `["categories"]`; allOf[1] properties: categories
- S3-I397 (interface): `MonthDetailBase.categories`: `{"type": "array", "items": {"$ref": "CategoryBase"}}`; required: yes; nullable: no; description: "The plan month categories.  Amounts (budgeted, activity, balance, etc.) are specific to the {month} parameter specified."
- S3-R77 (required): `MonthDetailBase.categories` and `MonthDetail.categories`: "Amounts (budgeted, activity, balance, etc.) are specific to the {month} parameter specified."
- S3-I398 (interface): Schema `MonthDetail`: `{"allOf": [{"$ref": "MonthSummary"}, {"type": "object"}]}`; allOf[1] required `["categories"]`; allOf[1] properties: categories
- S3-I399 (interface): `MonthDetail.categories`: `{"type": "array", "items": {"$ref": "Category"}}`; required: yes; nullable: no; description: "The plan month categories.  Amounts (budgeted, activity, balance, etc.) are specific to the {month} parameter specified."
- S3-I404 (interface): Schema `MoneyMovementsResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.money_movements` `{"type": "array", "items": {"$ref": "MoneyMovement"}}` required; `data.server_knowledge` `{"type": "integer", "format": "int64"}` required "The knowledge of the server"
- S3-I405 (interface): Schema `MoneyMovementBase`: `{"type": "object"}`; required `["id", "amount"]`; properties: id, month, moved_at, note, money_movement_group_id, performed_by_user_id, from_category_id, to_category_id, amount
- S3-I406 (interface): `MoneyMovementBase.id`: `{"type": "string", "format": "uuid"}`; required: yes; nullable: no; description: none
- S3-I407 (interface): `MoneyMovementBase.month`: `{"type": ["string", "null"], "format": "date"}`; required: no; nullable: yes; description: "The month of the money movement in ISO format (e.g. 2024-01-01)"
- S3-I408 (interface): `MoneyMovementBase.moved_at`: `{"type": ["string", "null"], "format": "date-time"}`; required: no; nullable: yes; description: "The date/time the money movement was processed on the server in ISO format (e.g. 2024-01-01T12:00:00Z)"
- S3-I409 (interface): `MoneyMovementBase.note`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: none
- S3-I410 (interface): `MoneyMovementBase.money_movement_group_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: "The id of the money movement group this movement belongs to"
- S3-I411 (interface): `MoneyMovementBase.performed_by_user_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: "The id of the user who performed the money movement"
- S3-I412 (interface): `MoneyMovementBase.from_category_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: "The id of the category the money was moved from"
- S3-D48 (definition): `MoneyMovementBase.from_category_id` (uuid, nullable): "The id of the category the money was moved from"
- S3-I413 (interface): `MoneyMovementBase.to_category_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: "The id of the category the money was moved to"
- S3-D49 (definition): `MoneyMovementBase.to_category_id` (uuid, nullable): "The id of the category the money was moved to"
- S3-I414 (interface): `MoneyMovementBase.amount`: `{"type": "integer", "format": "int64"}`; required: yes; nullable: no; description: "The amount of the money movement in milliunits format"
- S3-I415 (interface): Schema `MoneyMovement`: `{"allOf": [{"$ref": "MoneyMovementBase"}, {"type": "object"}]}`; allOf[1] properties: amount_formatted, amount_currency
- S3-I416 (interface): `MoneyMovement.amount_formatted`: `{"type": "string"}`; required: no; nullable: no; description: "The money movement amount formatted in the plan's currency format"
- S3-I417 (interface): `MoneyMovement.amount_currency`: `{"type": "number", "format": "double"}`; required: no; nullable: no; description: "The money movement amount as a decimal currency amount"
- S3-I418 (interface): Schema `MoneyMovementGroupsResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.money_movement_groups` `{"type": "array", "items": {"$ref": "MoneyMovementGroup"}}` required; `data.server_knowledge` `{"type": "integer", "format": "int64"}` required "The knowledge of the server"
- S3-I419 (interface): Schema `MoneyMovementGroup`: `{"type": "object"}`; required `["id", "group_created_at", "month"]`; properties: id, group_created_at, month, note, performed_by_user_id
- S3-I420 (interface): `MoneyMovementGroup.id`: `{"type": "string", "format": "uuid"}`; required: yes; nullable: no; description: none
- S3-I421 (interface): `MoneyMovementGroup.group_created_at`: `{"type": "string", "format": "date-time"}`; required: yes; nullable: no; description: "When the money movement group was created"
- S3-I422 (interface): `MoneyMovementGroup.month`: `{"type": "string", "format": "date"}`; required: yes; nullable: no; description: "The month of the money movement group in ISO format (e.g. 2024-01-01)"
- S3-I423 (interface): `MoneyMovementGroup.note`: `{"type": ["string", "null"]}`; required: no; nullable: yes; description: none
- S3-I424 (interface): `MoneyMovementGroup.performed_by_user_id`: `{"type": ["string", "null"], "format": "uuid"}`; required: no; nullable: yes; description: "The id of the user who performed the money movement group"
