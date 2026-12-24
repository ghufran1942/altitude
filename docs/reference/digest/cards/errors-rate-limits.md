# Errors, timeouts and rate limits

HTTP status, error IDs and names; request budget per token.

Sources: `sources/S1.md`, `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K2: S1-I21 and S1-I40 error bodies are not valid JSON as printed; S3-I56 to S3-I60 give the schema.
- K4: S1-R21 says "forbidden"; the status is 429 (S1-I32, S1-I40); 403 is used for other cases (S1-I27, S1-X08).

## Items

- S1-I22 (interface): HTTP 400, Error ID `400`, name `bad_request`: the request could not be understood due to malformed syntax or validation errors.
- S1-I23 (interface): HTTP 401, Error ID `401`, name `not_authorized`: missing, invalid, revoked or expired access token.
- S1-I24 (interface): HTTP 403, Error ID `403.1`, name `subscription_lapsed`: the subscription for this account has lapsed.
- S1-I25 (interface): HTTP 403, Error ID `403.2`, name `trial_expired`: the trial for this account has expired.
- S1-I26 (interface): HTTP 403, Error ID `403.3`, name `unauthorized_scope`: the supplied access token has a scope which does not allow access.
- S1-I27 (interface): HTTP 403, Error ID `403.4`, name `data_limit_reached`: the request will exceed one or more data limits in place to prevent abuse.
- S1-I28 (interface): HTTP 403, Error ID `403.5`, name `email_unconfirmed`: the email address for this account has not been confirmed.
- S1-I29 (interface): HTTP 404, Error ID `404.1`, name `not_found`: the specified URI does not exist.
- S1-I30 (interface): HTTP 404, Error ID `404.2`, name `resource_not_found`: the requested resource is not found (e.g. `/plans/123` when plan '123' does not exist).
- S1-I31 (interface): HTTP 409, Error ID `409`, name `conflict`: the resource cannot be saved during a PUT or POST request because it conflicts with an existing resource.
- S1-I32 (interface): HTTP 429, Error ID `429`, name `too_many_requests`: too many requests in a short amount of time (see Rate Limiting); "Wait awhile and try again."
- S1-I33 (interface): HTTP 500, Error ID `500`, name `internal_server_error`: the API experienced an unexpected error.
- S1-I34 (interface): HTTP 503, Error ID `503`, name `service_unavailable`: API access temporarily disabled (heavy load or maintenance), or a request timeout occurred.
- S1-C11 (constant): A request that processes a large amount of data and takes longer than 30 seconds to complete times out with `503` `service_unavailable`.
- S1-C18 (constant): An access token may be used for up to 200 requests per hour.
- S1-R21 (required): The limit is enforced within a rolling one-hour window: e.g. a token used at 12:30 PM and for 199 more requests up to 12:45 PM hits the limit, and further requests are forbidden until earlier requests fall outside the preceding one-hour window.
- S1-I40 (interface): Rate limit exceeded response, verbatim: `HTTP/1.1 429 Too Many Requests`, `Content-Type: application/json; charset=utf-8`, body `"error": {"id": "429" "name": "too_many_requests" "detail": "Too many requests"}`.
- S1-I79 (interface): A `429 Too Many Requests` response no longer includes an `X-Rate-Limit` response header.
- S1-C19 (constant): Each MCP connection is subject to the same rate limit as the API.
- S1-X15 (constraint): YNAB sets and enforces limits on API use at its sole discretion and they may change; any attempt to circumvent those limitations is a violation of the terms.
- S1-I21 (interface): Error responses have an HTTP status code other than `20X` and a body with an error object, verbatim: `{"error": {"id": "123" "name": "error_name" "detail": "Error detail"}}` (source shows no commas between members).
- S2-I4 (interface): Error response body: `Type: object` with field `error` (`Type: ErrorDetail`, `required`); ErrorDetail fields are collapsed in the snapshot

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-I56 (interface): Schema `ErrorResponse`: `{"type": "object"}`, required `["error"]`; `error` `{"$ref": "ErrorDetail"}` required
- S3-I57 (interface): Schema `ErrorDetail`: `{"type": "object"}`; required `["detail", "id", "name"]`; properties: id, name, detail
- S3-I58 (interface): `ErrorDetail.id`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I59 (interface): `ErrorDetail.name`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I60 (interface): `ErrorDetail.detail`: `{"type": "string"}`; required: yes; nullable: no; description: none
