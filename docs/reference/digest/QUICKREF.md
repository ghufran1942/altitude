# Digest quick reference

Topic -> card. Item IDs are defined in `sources/S1.md` (YNAB API) and `sources/S2.md` (YNAB API Endpoints v1). Index: `INDEX.md`. Conflicts: `conflicts.md`.

| Topic | Card | Contains |
| --- | --- | --- |
| API basics: transport, base URL, response wrapper, best practices | `cards/api-basics.md` | base URL `https://api.ynab.com/v1`, `data` wrapper, `null` for empty fields, error object, `GET /user`, best practices (C=4 R=9 I=9 D=2 X=1) |
| Authentication: access tokens and Personal Access Tokens | `cards/auth-tokens.md` | `Authorization: Bearer`, HTTPS only, Personal Access Token steps and lifetime (C=1 R=7 I=1 D=3 X=3) |
| OAuth applications: registration, Restricted Mode, rules | `cards/oauth-apps.md` | OAuth app form, redirect URIs, Restricted Mode limit 25 tokens, review 2-4 weeks, default plan selection, AI/MCP ban (C=3 R=5 I=5 D=2 X=4) |
| OAuth flows: implicit, authorization code, refresh, scope, state, PKCE | `cards/oauth-flows.md` | authorize and token URLs, `response_type`, token and refresh requests, `expires_in` 7200, `read-only` scope, `state`, PKCE S256 formula (F=1 C=4 R=3 I=13 D=4 X=2) |
| Errors, timeouts and rate limits | `cards/errors-rate-limits.md` | error table 400-503 with IDs and names, 30 s timeout, 200 requests per rolling hour, 429 body (C=3 R=1 I=17 X=1) |
| Data formats: milliunits, formatted amounts, dates, timezone | `cards/data-formats.md` | milliunits (1000 = one unit), `_formatted`/`_currency`, currency_format, ISO 8601 dates, UTC (F=1 C=8 I=10 D=1) |
| Delta requests and server knowledge | `cards/delta-requests.md` | delta resources, `server_knowledge`, `last_knowledge_of_server`, which responses carry knowledge (R=3 I=8 X=1) |
| Plans and plan settings | `cards/plans.md` | `plan_id`, `default`, `last-used`, `GET /plans`, `GET /plans/{plan_id}` export, settings, `/budgets` rename (R=2 I=13 D=1 X=1) |
| Accounts | `cards/accounts.md` | account fields, account types, create account (C=1 I=7 D=1) |
| Categories and category groups | `cards/categories.md` | category and group endpoints and fields, month category update (budgeted only), `internal` (R=2 I=22 D=1 X=1) |
| Category goals (targets) | `cards/category-goals.md` | `goal_target`, `goal_target_date`, `goal_frequency`, `goal_needs_whole_amount` rules and changelog (R=10 I=7 X=11) |
| Payees and payee locations | `cards/payees.md` | payee endpoints and fields, delete with `replacement_payee_id`, name rules, transfer payees, payee locations (R=2 I=18 D=2 X=6) |
| Plan months and money movements | `cards/months-money-movements.md` | plan month fields (to_be_budgeted, age_of_money), money movements and groups (I=8 D=2) |
| Transactions: read | `cards/transactions-read.md` | transaction list filters (`since_date` default one year, `until_date`, `type`), pending excluded, fields (C=3 R=1 I=16 D=1) |
| Transactions: create, update, delete, import IDs | `cards/transactions-write.md` | create/update bodies, splits, `import_id` format `YNAB:[milliunit_amount]:[iso_date]:[occurrence]`, max lengths, +/-10 day match (F=1 C=5 R=15 I=15 X=12) |
| Scheduled transactions | `cards/scheduled-transactions.md` | scheduled transaction endpoints and fields (I=12 D=1 X=1) |
| MCP server, client libraries, integrations | `cards/mcp-libraries.md` | MCP server URL and tools, official and community libraries, integrations (C=1 R=4 I=23 D=2 X=3) |
| API Terms of Service | `cards/terms.md` | API Terms of Service: authorized use, security, attribution footer, age 13, termination (C=2 R=6 X=9) |
| OAuth Application Requirements (privacy policy, permissions, naming) | `cards/oauth-requirements.md` | privacy policy content, minimum permissions, naming rules ("for YNAB"), no financial credentials (R=12 X=6) |
| Changelog: versions and dates | `cards/changelog.md` | changelog v1.0 to v1.95 by version, with dates (C=5 R=5 I=23 X=11) |
