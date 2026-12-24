# OAuth flows: implicit, authorization code, refresh, scope, state, PKCE

Token acquisition and refresh. Token lifetime 2 hours (S1-C06, S1-C07).

Sources: `sources/S1.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K3: unit of `expires_in` (S1-I11) is not stated.

## Items

- S1-D06 (definition): The YNAB API supports two OAuth grant types: Implicit Grant and Authorization Code Grant.
- S1-D07 (definition): Implicit Grant ("client-side flow"): the grant type for scenarios where the application Secret cannot be kept private, such as a browser or a mobile app.
- S1-X06 (constraint): The application Secret should never be visible or accessible by a client.
- S1-C06 (constant): Implicit Grant does not support refresh tokens; the access token expires 2 hours after it was granted, after which the user must be prompted again to authorize the application.
- S1-I04 (interface): Implicit authorization request URL: `https://app.ynab.com/oauth/authorize?client_id=[CLIENT_ID]&redirect_uri=[REDIRECT_URI]&response_type=token`; [CLIENT_ID] and [REDIRECT_URI] = values configured when creating the OAuth Application.
- S1-I05 (interface): Implicit authorization response: browser redirected to [REDIRECT_URI] with the access token in a fragment (hash) identifier named `access_token`, e.g. `https://quantumspending.com/#access_token=8bc63e42-1105-11e8-b642-0ed5f89f718b`.
- S1-D08 (definition): Authorization Code Grant ("server-side flow"): the grant type for server-side applications, private and under the developer's control, where the application Secret can be protected.
- S1-C07 (constant): Authorization Code Grant supports refresh tokens; the access token expires 2 hours after it was granted, after which the application can request a new access token without prompting the user again.
- S1-I07 (interface): Authorization request URL: `https://app.ynab.com/oauth/authorize?client_id=[CLIENT_ID]&redirect_uri=[REDIRECT_URI]&response_type=code`; [CLIENT_ID], [REDIRECT_URI] = values configured for the OAuth Application.
- S1-I08 (interface): Optional authorization request security parameters: `scope`, `state`, `code_challenge` (PKCE); see #oauth-authorization-parameters.
- S1-I09 (interface): Authorization response: browser redirected to [REDIRECT_URI] with the authorization code in query parameter `code`, e.g. `https://quantumspending.com/?code=8bc63e42-1105-11e8-b642-0ed5f89f718b`.
- S1-I10 (interface): Token request: `POST https://app.ynab.com/oauth/token` with body parameters `client_id` (= [CLIENT_ID] of step 1), `client_secret` (= application client secret), `redirect_uri` (= [REDIRECT_URI] of step 1), `grant_type` = `authorization_code`, `code` (= authorization code from step 2); example `curl -X POST https://app.ynab.com/oauth/token -d client_id=[CLIENT_ID] -d client_secret=[CLIENT_SECRET] -d redirect_uri=[REDIRECT_URI] -d grant_type=authorization_code -d code=[AUTHORIZATION_CODE]`.
- S1-I11 (interface): Token response body: `{"access_token": "0cd3d1c4-1107-11e8-b642-0ed5f89f718b", "token_type": "bearer", "expires_in": 7200, "refresh_token": "13ae9632-1107-11e8-b642-0ed5f89f718b"}`; `access_token` authenticates API requests.
- S1-R07 (required): The access token expiration is indicated by `expires_in`; to obtain a new access token without manual re-authorization, store the `refresh_token`.
- S1-I12 (interface): Refresh request: `POST https://app.ynab.com/oauth/token` with body parameters `client_id`, `client_secret`, `grant_type` = `refresh_token`, `refresh_token` (= `refresh_token` from the token response); example `curl -X POST https://app.ynab.com/oauth/token -d client_id=[CLIENT_ID] -d client_secret=[CLIENT_SECRET] -d grant_type=refresh_token -d refresh_token=[REFRESH_TOKEN]`.
- S1-I13 (interface): The refresh response is in the same format as an initial token response.
- S1-I14 (interface): `scope=read-only` requests read-only access to a plan, e.g. `https://app.ynab.com/oauth/authorize?client_id=[CLIENT_ID]&redirect_uri=[REDIRECT_URI]&response_type=token&scope=read-only`.
- S1-X08 (constraint): A token issued with the `read-only` scope used on an endpoint that modifies the plan (POST, PATCH, etc.) gets a `403 Forbidden` response.
- S1-R08 (required): If you do not need write access to a plan, use the read-only scope.
- S1-I15 (interface): Optional, recommended `state` parameter prevents CSRF; if specified, the same value is returned to [REDIRECT_URI] as a `state` parameter (e.g. `state=4cac8f43`).
- S1-R09 (required): The value of `state` should be unique for each request.
- S1-D09 (definition): PKCE (RFC 7636) protects the authorization code from interception by ensuring that the client exchanging the code is the same client that initiated the authorization request.
- S1-C08 (constant): `code_verifier`: a random string of 43-128 characters.
- S1-F01 (formula): `code_challenge` is derived from `code_verifier` using SHA-256; example: `CODE_VERIFIER=$(openssl rand -base64 32 | tr -d '=' | tr '/+' '_-')`; `CODE_CHALLENGE=$(echo -n "$CODE_VERIFIER" | openssl dgst -sha256 -binary | base64 | tr -d '=' | tr '/+' '_-')`; CODE_VERIFIER = random verifier string; CODE_CHALLENGE = base64 of the binary SHA-256 digest of CODE_VERIFIER with `=` removed, `/` replaced by `_` and `+` by `-`.
- S1-C09 (constant): PKCE challenge method: `code_challenge_method=S256`.
- S1-I16 (interface): PKCE authorization request: `https://app.ynab.com/oauth/authorize?client_id=[CLIENT_ID]&redirect_uri=[REDIRECT_URI]&response_type=code&code_challenge=[CODE_CHALLENGE]&code_challenge_method=S256`.
- S1-I17 (interface): PKCE token request includes the original `code_verifier`: `curl -X POST https://app.ynab.com/oauth/token -d client_id=[CLIENT_ID] -d client_secret=[CLIENT_SECRET] -d grant_type=authorization_code -d code=[AUTHORIZATION_CODE] -d redirect_uri=[REDIRECT_URI] -d code_verifier=[CODE_VERIFIER]`.
