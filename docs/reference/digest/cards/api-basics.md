# API basics: transport, base URL, response wrapper, best practices

Read before any YNAB API call.

Sources: `sources/S1.md`, `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

## Items

- S1-D01 (definition): The YNAB API is REST based, uses the JSON data format and is secured with HTTPS.
- S1-D10 (definition): The current version of the API ("v1") is mostly read-only, supporting `GET` requests, with some `POST`, `PATCH`, and `DELETE` requests on several resources.
- S2-R1 (required): The API uses a REST based design, leverages the JSON data format, and relies upon HTTPS for transport.
- S2-R2 (required): The API responds with meaningful HTTP response codes, and if an error occurs it includes error details in the response body.
- S1-R12 (required): The API responds with meaningful HTTP response codes and, if an error occurs, includes error details in the response body.
- S1-R13 (required): The API supports Cross-Origin Resource Sharing (CORS), which allows use directly from a web application.
- S1-C10 (constant): Base URL: `https://api.ynab.com/v1`; full endpoint list at https://api.ynab.com/v1.
- S2-C2 (constant): Server base URL: `https://api.ynab.com/v1`
- S2-C1 (constant): API document version `v1.95.0`; OpenAPI version `OAS 3.1.1`
- S1-X09 (constraint): The former base URL `https://api.youneedabudget.com/v1` (moved in 2023) continues to function, but all API consumers should be updated to use `https://api.ynab.com/v1`.
- S1-I87 (interface): "The documentation also lets you "Test Request" on each endpoint directly within the page."
- S1-I01 (interface): Example request: `curl -H "Authorization: Bearer <ACCESS_TOKEN>" https://api.ynab.com/v1/plans`; example response: `HTTP/1.1 200 OK`, `Content-Type: application/json; charset=utf-8`, body `{"data": {"plans": [{"id": "6ee704d9-ee24-4c36-b1a6-cb8ccf6a216c", "name": "My Plan", "last_modified_on": "2017-12-01T12:40:37.867Z", "first_month": "2017-11-01", "last_month": "2017-11-01"}]}}`.
- S2-I2 (interface): Request body media type `application/json`, sent with header `Content-Type: application/json`; the body is marked `required`
- S1-I19 (interface): Successful responses return a wrapper object with a `data` property containing the resource data; the name of the object inside `data` corresponds to the requested resource, e.g. `/plans` -> `{"data": {"plans": [{"id": "cee64af3-a3df-425e-a18a-980e7ec10dc2", ...}, {"id": "55697d98-b942-4f29-97d8-f870edd001d6", ...}]}}`.
- S1-I20 (interface): Single resource example: `/accounts/{account_id}` -> `{"data": {"account": {"id": "16da87a0-66c7-442f-8216-a3daf9cb82a8", ...}}}`.
- S2-I3 (interface): Success response body: `Type: object` with field `data` (`Type: object`, `required`)
- S1-R19 (required): Response data properties that have no data are specified as `null` rather than omitted, e.g. a transaction without a payee has `"payee_id": null`.
- S1-I21 (interface): Error responses have an HTTP status code other than `20X` and a body with an error object, verbatim: `{"error": {"id": "123" "name": "error_name" "detail": "Error detail"}}` (source shows no commas between members).
- S2-I4 (interface): Error response body: `Type: object` with field `error` (`Type: ErrorDetail`, `required`); ErrorDetail fields are collapsed in the snapshot
- S2-I5 (interface): `GET /user` "Returns authenticated user information"; 200 `{"data": {"user": {"id": "<uuid>"}}}`
- S1-R15 (required): Cache data received from the API when possible to avoid unnecessary traffic.
- S1-R16 (required): Using Delta Requests, where supported, is highly recommended.
- S1-R17 (required): Always anticipate that errors or exceptions (connection problems, complete outage) may occur and build in accommodations for them.
- S1-R18 (required): Use the most specific request possible, e.g. request a single category from `/plans/{plan_id}/categories/{category_id}` rather than all categories.
- S1-C01 (constant): API support contact: api@ynab.com; "we may need up to a week to respond"; support is limited and does not include detailed coding assistance.

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-C1 (constant): `openapi`: `3.1.1`; `info.version`: `1.95.0`; `info.title`: `YNAB API Endpoints`
- S3-R1 (required): "Our API uses a REST based design, leverages the JSON data format, and relies upon HTTPS for transport."
- S3-R2 (required): "We respond with meaningful HTTP response codes and if an error occurs, we include error details in the response body."
- S3-I1 (interface): "Read the [API Documentation](https://api.ynab.com) for more information about the API, including how to obtain an access token and how to use it to make requests."
- S3-C2 (constant): Server base URL: `https://api.ynab.com/v1` (only entry of `servers`)
- S3-I2 (interface): Top-level `security`: `[{"bearer": []}]`; no operation in `paths` declares its own `security`, so every operation uses scheme `bearer` (see `components.securitySchemes.bearer`)
- S3-D1 (definition): Tag `User`: "The currently authenticated user"
- S3-I3 (interface): `GET /user`; operationId `getUser`; tag `User`; summary "Get user"; description "Returns authenticated user information"; parameters: none; requestBody: none; responses (application/json): 200 "The user info" -> `UserResponse`
- S3-I61 (interface): Schema `UserResponse`: `{"type": "object"}`, required `["data"]`; `data` `{"type": "object"}` required; `data.user` `{"$ref": "User"}` required
- S3-I62 (interface): Schema `User`: `{"type": "object"}`; required `["id"]`; properties: id
- S3-I63 (interface): `User.id`: `{"type": "string", "format": "uuid"}`; required: yes; nullable: no; description: none
