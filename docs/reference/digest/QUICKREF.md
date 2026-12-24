# Digest quick reference

Topic -> card. Item IDs are defined in `sources/S1.md` (YNAB API), `sources/S2.md` (YNAB API Endpoints v1) and `sources/S3.md` (OpenAPI specification `api-1.json`). Index: `INDEX.md`. Conflicts: `conflicts.md`.

| Topic | Card | Contains |
| --- | --- | --- |
| API basics: transport, base URL, response wrapper, best practices | `cards/api-basics.md` | base URL `https://api.ynab.com/v1`, `data` wrapper, `null` for empty fields, error object, `GET /user`, best practices; S3: `openapi` 3.1.1, tag definitions, `User` schema (C=6 R=11 I=15 D=3 X=1) |
| Authentication: access tokens and Personal Access Tokens | `cards/auth-tokens.md` | `Authorization: Bearer`, HTTPS only, Personal Access Token steps and lifetime; S3: security scheme `bearer` (C=1 R=7 I=3 D=3 X=3) |
| OAuth applications: registration, Restricted Mode, rules | `cards/oauth-apps.md` | OAuth app form, redirect URIs, Restricted Mode limit 25 tokens, review 2-4 weeks, default plan selection, AI/MCP ban (C=3 R=5 I=5 D=2 X=4) |
| OAuth flows: implicit, authorization code, refresh, scope, state, PKCE | `cards/oauth-flows.md` | authorize and token URLs, `response_type`, token and refresh requests, `expires_in` 7200, `read-only` scope, `state`, PKCE S256 formula (F=1 C=4 R=3 I=13 D=4 X=2) |
| Errors, timeouts and rate limits | `cards/errors-rate-limits.md` | error table 400-503 with IDs and names, 30 s timeout, 200 requests per rolling hour, 429 body; S3: `ErrorResponse`, `ErrorDetail` schema (C=3 R=1 I=22 X=2) |
| Data formats: milliunits, formatted amounts, dates, timezone | `cards/data-formats.md` | milliunits (1000 = one unit), `_formatted`/`_currency`, currency_format, ISO 8601 dates, UTC; S3: `DateFormat`, `CurrencyFormat` schemas (F=1 C=8 R=2 I=21 D=1) |
| Delta requests and server knowledge | `cards/delta-requests.md` | delta resources, `server_knowledge`, `last_knowledge_of_server`, which responses carry knowledge; S3: `last_knowledge_of_server` parameter (R=4 I=14 X=1) |
| Plans and plan settings | `cards/plans.md` | `plan_id`, `default`, `last-used`, `GET /plans`, `GET /plans/{plan_id}` export, settings, `/budgets` rename; S3: `PlanSummary`, `PlanDetail` (full export), `PlanSettings` schemas (R=6 I=46 D=3 X=1) |
| Accounts | `cards/accounts.md` | account fields, account types, create account; S3: `AccountBase`, `Account`, `SaveAccount`, `AccountType` schemas (C=1 R=2 I=49 D=5) |
| Categories and category groups | `cards/categories.md` | category and group endpoints and fields, month category update (budgeted only), `internal`; S3: `CategoryBase` amounts, `Category`, `SaveCategory`, `SaveMonthCategory` schemas (R=9 I=73 D=5 X=3) |
| Category groups | `cards/category-groups.md` | `CategoryGroup`, `CategoryGroupWithCategories`, `SaveCategoryGroup`, create and update group (C=1 R=2 I=26) |
| Category goals (targets) | `cards/category-goals.md` | `goal_target`, `goal_target_date`, `goal_frequency`, `goal_needs_whole_amount` rules and changelog; S3: `goal_*` fields, `goal_type` enum, `SaveCategory` goal fields (F=1 C=5 R=24 I=26 D=12 X=18) |
| Payees and payee locations | `cards/payees.md` | payee endpoints and fields, delete with `replacement_payee_id`, name rules, transfer payees, payee locations; S3: `Payee`, `PayeeCategorization`, `PostPayee`, `SavePayee`, `PayeeLocation` schemas (C=2 R=9 I=57 D=9 X=13) |
| Plan months and money movements | `cards/months-money-movements.md` | plan month fields (to_be_budgeted, age_of_money), money movements and groups; S3: `MonthSummary`, `MonthDetail`, `MoneyMovement`, `MoneyMovementGroup` schemas (R=2 I=62 D=11) |
| Transactions: read | `cards/transactions-read.md` | transaction list filters (`since_date` default one year, `until_date`, `type`), pending excluded, fields; S3: list operations, `TransactionsResponse`, `HybridTransactionsResponse` (C=4 R=3 I=32 D=3) |
| Transaction read schemas | `cards/transaction-schemas.md` | `TransactionSummaryBase` fields (transfer, matched, import, deleted), `TransactionDetail`, `HybridTransaction`, flag and cleared enums (R=6 I=42 D=3) |
| Transactions: create, update, delete, import IDs | `cards/transactions-write.md` | create/update bodies, splits, `import_id` format `YNAB:[milliunit_amount]:[iso_date]:[occurrence]`, max lengths, +/-10 day match; S3: write operations, wrappers, `SaveTransactionsResponse`, deprecated import (F=1 C=5 R=23 I=28 X=16) |
| Transaction save schemas | `cards/transaction-save-schemas.md` | `NewTransaction`, `ExistingTransaction`, `SaveTransactionWithIdOrImportId`, `SaveTransactionWithOptionalFields`, `import_id` maxLength 36 (C=7 R=13 I=22 X=6) |
| Subtransactions (split transactions) | `cards/subtransactions.md` | `SubTransactionBase`, `SubTransaction`, `SaveSubTransaction`, split rules (C=2 R=3 I=24 D=3 X=6) |
| Scheduled transactions | `cards/scheduled-transactions.md` | scheduled transaction endpoints and fields; S3: scheduled transaction schemas, `frequency` enum (C=3 R=5 I=70 D=5 X=3) |
| MCP server, client libraries, integrations | `cards/mcp-libraries.md` | MCP server URL and tools, official and community libraries, integrations (C=1 R=4 I=23 D=2 X=3) |
| API Terms of Service | `cards/terms.md` | API Terms of Service: authorized use, security, attribution footer, age 13, termination (C=2 R=6 X=9) |
| OAuth Application Requirements (privacy policy, permissions, naming) | `cards/oauth-requirements.md` | privacy policy content, minimum permissions, naming rules ("for YNAB"), no financial credentials (R=12 X=6) |
| Changelog: versions and dates | `cards/changelog.md` | changelog v1.0 to v1.95 by version, with dates (C=5 R=5 I=23 X=11) |
