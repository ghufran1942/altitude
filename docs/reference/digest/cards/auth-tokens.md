# Authentication: access tokens and Personal Access Tokens

Bearer token on every request; Personal Access Token for one account owner.

Sources: `sources/S1.md`, `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

## Items

- S1-R01 (required): All API resources require a valid access token for authentication.
- S1-R11 (required): Requests must use HTTP Bearer Authentication (RFC6750) with the token in the `Authorization` request header: `Authorization: Bearer <ACCESS_TOKEN>`.
- S2-I1 (interface): Authentication is required; selected auth type `bearer`; request header `Authorization: Bearer YOUR_SECRET_TOKEN` (YOUR_SECRET_TOKEN = the access token; how to obtain it is in the separate "API Documentation")
- S1-R14 (required): TLS (HTTPS) is enforced on all requests; an access token must be provided with each request.
- S1-D11 (definition): An access token is tied directly to a YNAB account but can be independently revoked.
- S1-D02 (definition): There are two ways to obtain access tokens: Personal Access Tokens and OAuth Applications.
- S1-D03 (definition): Personal Access Token: an access token created by an account owner and intended to be used only by that same account owner, without a full OAuth authentication flow.
- S1-R49 (required): "If you are an individual developer and want to simply access your own account through the API, Personal Access Tokens are the best choice." (figure: "If you are an individual developer and want to access your budget through the API, Personal Access Tokens are the best choice.")
- S1-X01 (constraint): Personal Access Tokens should not be shared and are intended for individual usage scenarios ("Never share these tokens with anyone else and please let us know if a third-party asks for one.").
- S1-R45 (required): "To use the YNAB API to access your account, you must first configure authentication settings."
- S1-R02 (required): To obtain a Personal Access Token: sign in, go to "Account Settings" > "Developer Settings" (https://app.ynab.com/settings/developer), click "New Token" under Personal Access Tokens, enter the current password and click "Generate".
- S1-R03 (required): The token cannot be retrieved later ("This token will never be visible again so you should copy it now!"), so it should be stored in a safe place.
- S1-C02 (constant): Personal Access Token lifetime: "This new token will not expire but can be revoked at any time from this same screen."
- S1-X02 (constraint): Do not share the access token with anyone or ask for anyone else's access token; treat it with as much care as the main account password.
- S1-X12 (constraint): Access tokens must be handled securely and never be exposed to a third party.

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-I2 (interface): Top-level `security`: `[{"bearer": []}]`; no operation in `paths` declares its own `security`, so every operation uses scheme `bearer` (see `components.securitySchemes.bearer`)
- S3-I425 (interface): Security scheme `bearer`: `{"type": "http", "scheme": "bearer"}`; the header form is not written in this file
