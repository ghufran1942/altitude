# Category groups

Category group schemas, list response and create/update bodies. Category fields: `categories.md`; goals: `category-goals.md`.

Sources: `sources/S1.md`, `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

## Items from S1 and S2 (also on `categories.md`)

- S2-I21 (interface): `GET /plans/{plan_id}/categories` "Returns all categories grouped by category group"; query `last_knowledge_of_server`; 200 `data.category_groups[]` (fields `id`, `name`, `hidden`, `internal`, `deleted`, `categories[]`) and `data.server_knowledge`; 404
- S2-I33 (interface): `POST /plans/{plan_id}/category_groups` "Creates a new category group"; body `category_group` (`Type: SaveCategoryGroup`, `required`), example `{"category_group": {"name": ""}}`; 201 `data.category_group` (`id`, `name`, `hidden`, `internal`, `deleted`), `data.server_knowledge`; 400
- S2-I85 (interface): Body description: "The category group to create."
- S2-I34 (interface): `PATCH /plans/{plan_id}/category_groups/{category_group_id}`; path `category_group_id` (`Type: string`, `required`); body `category_group` (`Type: SaveCategoryGroup`, `required`), example `{"category_group": {"name": ""}}`; 200 `data.category_group`, `data.server_knowledge`; 400
- S2-I86 (interface): Path parameter `category_group_id` description: "The id of the category group"
- S2-I87 (interface): Body description: "The category group to update"
- S1-I68 (interface): Category and category group responses include boolean `internal`: true when the resource is internally used and not user generated.
- S1-I74 (interface): `POST /plans/{plan_id}/categories`, `POST /plans/{plan_id}/category_groups` and `PATCH /plans/{plan_id}/category_groups/{category_group_id}` added.

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-I20 (interface): `POST /plans/{plan_id}/category_groups`; operationId `createCategoryGroup`; tag `Categories`; summary "Create a category group"; description "Creates a new category group"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I10); requestBody: required true, `application/json`, schema `PostCategoryGroupWrapper`, description "The category group to create."; `x-codegen-request-body-name`: `data`; responses (application/json): 201 "The category group was successfully created" -> `SaveCategoryGroupResponse`; 400 "The request could not be understood due to malformed syntax or validation error(s)." -> `ErrorResponse`
- S3-I21 (interface): `PATCH /plans/{plan_id}/category_groups/{category_group_id}`; operationId `updateCategoryGroup`; tag `Categories`; summary "Update a category group"; description "Update a category group"; parameters: `plan_id` (path, required: true, `{"type": "string"}`, description S3-I5); `category_group_id` (path, required: true, `{"type": "string"}`, description "The id of the category group"); requestBody: required true, `application/json`, schema `PatchCategoryGroupWrapper`, description "The category group to update"; `x-codegen-request-body-name`: `data`; responses (application/json): 200 "The category group was successfully updated" -> `SaveCategoryGroupResponse`; 400 "The request could not be understood due to malformed syntax or validation error(s)" -> `ErrorResponse`
- S3-I137 (interface): Schema `CategoriesResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.category_groups` `{"type": "array", "items": {"$ref": "CategoryGroupWithCategories"}}` required; `data.server_knowledge` `{"type": "integer", "format": "int64"}` required "The knowledge of the server"
- S3-I139 (interface): Schema `CategoryGroupWithCategories`: `{"allOf": [{"$ref": "CategoryGroup"}, {"type": "object"}]}`; allOf[1] required `["categories"]`; allOf[1] properties: categories
- S3-I140 (interface): `CategoryGroupWithCategories.categories`: `{"type": "array", "items": {"$ref": "Category"}}`; required: yes; nullable: no; description: "Category group categories.  Amounts (assigned, activity, available, etc.) are specific to the current plan month (UTC)."
- S3-R26 (required): `CategoryGroupWithCategories.categories`: "Amounts (assigned, activity, available, etc.) are specific to the current plan month (UTC)."
- S3-I141 (interface): Schema `CategoryGroup`: `{"type": "object"}`; required `["deleted", "hidden", "internal", "id", "name"]`; properties: id, name, hidden, internal, deleted
- S3-I142 (interface): `CategoryGroup.id`: `{"type": "string", "format": "uuid"}`; required: yes; nullable: no; description: none
- S3-I143 (interface): `CategoryGroup.name`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I144 (interface): `CategoryGroup.hidden`: `{"type": "boolean"}`; required: yes; nullable: no; description: "Whether or not the category group is hidden"
- S3-I145 (interface): `CategoryGroup.internal`: `{"type": "boolean"}`; required: yes; nullable: no; description: "Whether or not the category group is internal"
- S3-I146 (interface): `CategoryGroup.deleted`: `{"type": "boolean"}`; required: yes; nullable: no; description: "Whether or not the category group has been deleted.  Deleted category groups will only be included in delta requests."
- S3-R27 (required): `CategoryGroup.deleted`: "Deleted category groups will only be included in delta requests."
- S3-I191 (interface): Schema `SaveCategoryGroupResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.category_group` `{"$ref": "CategoryGroup"}` required; `data.server_knowledge` `{"type": "integer", "format": "int64"}` required "The knowledge of the server"
- S3-I289 (interface): Schema `PostCategoryGroupWrapper`: `{"type": "object"}`, required `["category_group"]`; `category_group` `{"$ref": "SaveCategoryGroup"}` required
- S3-I290 (interface): Schema `PatchCategoryGroupWrapper`: `{"type": "object"}`, required `["category_group"]`; `category_group` `{"$ref": "SaveCategoryGroup"}` required
- S3-I291 (interface): Schema `SaveCategoryGroup`: `{"type": "object"}`; required `["name"]`; properties: name
- S3-I292 (interface): `SaveCategoryGroup.name`: `{"type": "string", "maxLength": 50}`; required: yes; nullable: no; description: "The name of the category group. The name must be a maximum of 50 characters."
- S3-C20 (constant): `SaveCategoryGroup.name` (`maxLength: 50`): "The name must be a maximum of 50 characters."
