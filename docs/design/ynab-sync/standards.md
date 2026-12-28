# ynab-sync: standards

## Scope of this file

| Item | Value |
| --- | --- |
| Languages | Bash (`sandbox/`); Rust 2021 (`backend/`, Axum 0.8, sqlx 0.8, Tokio); JavaScript ES modules with React 18 JSX (`frontend/`, Vite, Vitest); SQL for PostgreSQL 16 (`database/migrations/`, `database/tests/`); Docker Compose YAML and env files (`deploy/`) |
| Domain | Personal finance web service; import of financial data from a third-party REST API (data pipeline); one third-party credential held by the server (security-sensitive) |
| Toolchain in the repository | `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test`, Vitest, `vite build`, `sandbox/test-db.sh`, `cargo audit`, `npm audit`, gitleaks (CI t2) |

## Selected standards

| Standard | Source | Used for |
| --- | --- | --- |
| YNAB API rules: Bearer header (RFC 6750), HTTPS, token care, rate limit, delta requests, null fields, ISO dates in UTC, base URL, terms | Digest: S1-R11, S1-R14, S1-X01, S1-X02, S1-X12, S1-X15, S1-C18, S1-R16, S1-R17, S1-R19, S1-I36, S1-C17, S1-C10, S1-X09, S1-R25, S1-X16, S1-X17, S1-X22 | ST-01 to ST-07, ST-33 to ST-35 |
| YNAB OpenAPI specification as the wire contract | Digest: S3 (`api-1.json`, S3-C1) | ST-07, ST-09 |
| Rust API Guidelines (C-GOOD-ERR, C-DEBUG) | Registry, Rust row | ST-04, ST-22 |
| Rust Style Guide through `rustfmt` | Registry, Rust row | ST-20 |
| Clippy with `-D warnings`, plus restriction lints | Registry, Rust row | ST-13, ST-21, ST-08 |
| `cargo-deny` licence check | Registry, Rust row | ST-40 |
| SQL: forward-only migrations, migration tests | Registry, SQL row | ST-23, ST-24 |
| Financial calculation: exact money type, explicit rounding mode, UTC instants, idempotent submission, audit trail | Registry, domain row | ST-08, ST-10, ST-32, ST-27, ST-42 |
| Data pipelines: idempotent restartable stages, schema validated at boundaries, no silent row loss | Registry, domain row | ST-26, ST-27, ST-28, ST-07 |
| Web APIs: RFC 9110 status semantics | Registry, domain row | ST-29 |
| Security-sensitive services: OWASP ASVS 4.0.3 V7.1 (no credentials in logs), V8.3 (sensitive data not sent to clients); CWE-532, CWE-209 | Registry, domain row | ST-03, ST-04, ST-31 |
| Existing repository conventions: composite `(id, user_id)` foreign keys (`database/migrations/0001_init.sql` header), every query limited to the signed-in user (`backend/src/routes/budget.rs` header), error body `{"error": "..."}` (`backend/src/error.rs`), local store mirrors cloud store call for call (`frontend/src/lib/budget/localBudgetStore.js` header) | Code | ST-24, ST-25, ST-30, ST-37 |
| Default style rules | This pipeline | ST-11 to ST-19 |

Not adopted: TypeScript `strict` and typescript-eslint (registry, JavaScript row). The frontend has no TypeScript and no ESLint; adding them would change every file in `frontend/src`. No enforcement exists for them, so they are dropped.

## Rules

Pure modules (ST-11, ST-12):

| Side | Pure modules |
| --- | --- |
| Backend | `backend/src/ynab/wire.rs`, `backend/src/ynab/model.rs`, `backend/src/ynab/money.rs`, `backend/src/ynab/map.rs`, `backend/src/ynab/map_accounts.rs`, `backend/src/ynab/map_categories.rs`, `backend/src/ynab/map_months.rs`, `backend/src/ynab/map_transactions.rs` |
| Frontend | `frontend/src/lib/budget/splits.js`, `frontend/src/lib/budget/groups.js`, `frontend/src/lib/budget/allocations.js` |

| ID | Rule | From | Enforcement |
| --- | --- | --- | --- |
| ST-01 | Every YNAB request sends the access token only in the `Authorization: Bearer <token>` header. | S1-R11, RFC 6750 2.1 | review: a request built in `backend/src/ynab/client.rs` that puts the token anywhere other than `bearer_auth` |
| ST-02 | The YNAB base URL `https://api.ynab.com/v1` is written in exactly one file under `backend/src`, and in no file under `backend/tests`. | S1-C10, S1-X09, S1-R14, A23 | archtest: `backend/tests/arch.rs` counts files under `backend/src` that contain `api.ynab.com` (at most 1) and files under `backend/tests` that contain it (0, `arch.rs` excluded) |
| ST-03 | The YNAB token is never written to a log line, an error text, an API response or the database. | S1-X01, S1-X02, S1-X12, CWE-532, ASVS V7.1 | review: a diff that logs, formats, serializes or stores a value of type `Secret` or the `YNAB_TOKEN` variable |
| ST-04 | The type that holds the token (`Secret`) has a `Debug` that prints no part of the value, and has no `Display`, `Serialize` or public accessor other than one `expose()` method used by the YNAB client. `Clone` is allowed, because `Config` is cloned (decisions.md A62). | CWE-532, Rust API Guidelines C-DEBUG | review: a change to `Secret` that adds a derive, an impl or a caller of `expose()` outside `backend/src/ynab/client.rs` |
| ST-05 | The backend never retries a failed YNAB request and never sends two YNAB requests at the same time for one token. | S1-X15, S1-C18, S1-R21 | review: a loop, retry, `join!` or `spawn` around a `YnabClient` call |
| ST-06 | Every sync after the first sends `last_knowledge_of_server`. | S1-R16, S1-R20, S1-R15 | review: a call of `get_plan` with `None` outside the replace path in `backend/src/ynab/sync.rs` |
| ST-07 | A YNAB response field that S3 marks as not required or nullable is an `Option` or has `#[serde(default)]`; an absent array is empty. | S1-R19, S3-I87 to S3-I96, data pipelines (schema validated at boundaries) | review: a field in `backend/src/ynab/wire.rs` without `Option` or `#[serde(default)]` whose S3 item says "required: no" or "nullable: yes" |
| ST-08 | Backend code does no floating-point arithmetic. Money is `i64` cents. | Registry, financial domain | lint: `#![cfg_attr(not(test), deny(clippy::float_arithmetic))]` in `backend/src/lib.rs` and `backend/src/main.rs` |
| ST-09 | The YNAB wire types read only milliunit amounts: no `_currency` or `_formatted` field, no `f32` or `f64`. | S1-D12, S1-I70 | archtest: `backend/tests/arch.rs` asserts `backend/src/ynab/wire.rs`, if present, contains none of `_currency`, `_formatted`, `f32`, `f64` anywhere in the file, test names and comments included |
| ST-10 | Milliunits become cents only through `money::cents_from_milliunits`, rounding half away from zero. | S1-F02, S1-C12, S1-C13, A11, registry (explicit rounding mode) | review: a division or multiplication of an amount by 10 or 1000 outside `backend/src/ynab/money.rs` |
| ST-11 | A pure module imports no I/O, clock, environment or randomness. | Default style | archtest: `backend/tests/arch.rs` and `frontend/src/lib/budget/arch.test.js` assert each listed pure module, if present, contains none of: Rust `sqlx`, `reqwest`, `tokio`, `axum`, `std::fs`, `std::env`, `std::net`, `std::time`, `Utc::now`, `Local::now`, `rand`, `new_v4`, `tracing`; JavaScript `fetch(`, `localStorage`, `Date.now(`, `new Date()`, `Math.random(`, `import.meta`, `console.`, and no `import` other than a relative `./` path |
| ST-12 | A pure module has no global or interior mutability. | Default style | archtest: the same tests assert no `static mut`, `thread_local!`, `Cell<`, `RefCell<`, `Mutex<`, `RwLock<`, `OnceLock<`, `OnceCell<` (Rust), and no top-level `let` or `var` (JavaScript) |
| ST-13 | No `unwrap`, `expect`, `panic!`, `todo!` or `unimplemented!` outside tests. | Default style (errors as values) | lint: `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::todo, clippy::unimplemented))]` in `backend/src/lib.rs` and `backend/src/main.rs` |
| ST-14 | No `Result` is discarded in `backend/src/ynab/` or `backend/src/routes/sync.rs` (`let _ =`, `.ok()` with no use, `unwrap_or_default` on an error path). | Default style (errors as values) | review: such an expression in those paths |
| ST-15 | Kinds, modes and months cross module boundaries as enums or newtypes (`AccountKind`, `EnvelopeKind`, `TxKind`, `LinkKind`, `SyncMode`, `Month`), not as `bool` or bare `String`. | Default style (illegal states unrepresentable) | review: a `pub fn` parameter or `pub` field in `backend/src/ynab/` of type `bool`, or a `String` that holds a kind, mode or month. `LastRun.status` is not a kind, mode or month and stays a `String` (decisions.md A62) |
| ST-16 | A loop that only maps, filters or folds is written with iterator adapters (Rust) or `map`/`filter`/`reduce` (JavaScript). | Default style | review: a `for` loop whose body only pushes a transformed or filtered item, or only adds to an accumulator |
| ST-17 | No new trait, generic helper, base component or factory until it has two callers or a requirement asks for it. | Default style (Rule of Three) | review: a new `trait`, generic `fn`, or shared component with one caller |
| ST-18 | No `macro_rules!`, no `std::any` downcast, no JavaScript `eval` or `Proxy`, and no expression over 100 characters that chains more than three combinators or ternaries. | Default style (Kernighan's Law) | review: any of those in a diff |
| ST-19 | A change made for performance carries a before/after measurement in its commit message. | Default style | review: a commit whose message or code comment claims a speed or size gain |
| ST-20 | Rust code is formatted by `rustfmt` with the default settings. | Rust Style Guide | lint: `cargo fmt --check` |
| ST-21 | Clippy default lints are errors for all targets. | Registry, Rust row | lint: `cargo clippy --all-targets --locked -- -D warnings` |
| ST-22 | Every new error enum derives `thiserror::Error` and has a `Display` text for each variant. | Rust API Guidelines C-GOOD-ERR | review: a new `enum` named `*Error` in `backend/src` without `#[derive(thiserror::Error)]` |
| ST-23 | A migration file that is on the default branch is never edited or deleted. A schema change is a new numbered file. | Registry, SQL row | review: a diff that changes or deletes an existing file in `database/migrations/` |
| ST-24 | Every new user-owned table has `user_id` with `on delete cascade`, `unique (id, user_id)` when other rows refer to it, and every reference between user-owned rows is a composite foreign key that includes `user_id`. Each new migration has a test file in `database/tests/`. | `database/migrations/0001_init.sql` header; registry, SQL row (migration tests) | review: a `create table` or `references` in `database/migrations/` that breaks the rule, or a new migration without a new file in `database/tests/` |
| ST-25 | Every SQL statement on a user-owned table in `backend/src` is limited by `user_id`. | `backend/src/routes/budget.rs` header | review: a statement in `backend/src` on a user-owned table without `user_id =` |
| ST-26 | All writes of one sync use the one database transaction of that sync; only `backend/src/ynab/sync.rs` opens or commits it. | A8; registry, data pipelines | archtest: `backend/tests/arch.rs` asserts every file `backend/src/ynab/apply*.rs` contains none of `PgPool`, `.begin(`, `.commit(` |
| ST-27 | Applying the same YNAB response twice gives the same database state. Exception: a transfer whose change set also deletes its other side gets a new row, with another id and `created_at` (decisions.md A172). | Registry, data pipelines (idempotent) and financial domain (idempotent submission) | review: an `insert` in `backend/src/ynab/apply*.rs` that is not preceded by a link lookup and followed by a link write |
| ST-28 | Every YNAB entity that the sync does not apply is counted in the sync report. Exception: a transfer side whose counterpart is in the export but does not point back, because it is malformed data (S3-I258, S3-D37) and the balance check (R-090) shows the difference (decisions.md A133). | Registry, data pipelines (no silent row loss) | review: a `continue`, `filter` or early return in `backend/src/ynab/map*.rs` or `apply*.rs` that drops an entity without a counter |
| ST-29 | HTTP status codes follow RFC 9110: 400 bad input, 404 unknown or hidden resource, 409 conflict with current state, 502 upstream failure, 503 read-only standby. | Registry, Web APIs | review: a new `ApiError` variant or a new mapping to a status code |
| ST-30 | Every error response body that a handler builds is `{"error": "<text>"}`, built through `ApiError`. The plain text that axum sends for a body or query it cannot read stays on the budget routes (decisions.md A123). | `backend/src/error.rs` | review: a handler that returns an error body without `ApiError` |
| ST-31 | Error text sent to a client, on every route, names no secret, no SQL text, no text of the database and no stack trace. The full text goes to the server log. | CWE-209, ASVS V8.3; decisions.md Addendum 2026-12-25, Q1 | review: a `format!` or `to_string` into an `ApiError` text that includes a `sqlx::Error`, a `DatabaseError` message, a token or a `Debug` value |
| ST-32 | Instants are `timestamptz` in UTC; YNAB dates are stored as SQL `date` with no time-zone conversion. | S1-I36, S1-C17; registry, financial domain | review: a new `timestamp` (without time zone) column, or `chrono::Local` or `NaiveDateTime` in new code |
| ST-33 | The sync user interface shows the S1-R25 disclaimer text verbatim. | S1-R25 | review: a diff that edits or removes the disclaimer constant in `frontend/src/components/budget/SyncPanel.jsx` |
| ST-34 | No Altitude application name, page title, manifest name or host name contains "YNAB" or "You Need A Budget". | S1-X22, S1-X17 | review: a diff that adds either string to `frontend/index.html`, `frontend/vite.config.js`, `capacitor.config.*`, `deploy/` host names or `tunnel/` |
| ST-35 | The backend sends YNAB data to no host other than the database; its only outbound HTTP host is the YNAB base URL. | S1-X16, S1-X12 | review: a new outbound HTTP call in `backend/src` |
| ST-36 | Tests at T0 and T1 open no network connection outside the local machine; the YNAB client is tested against a local fake server. | A23; `.devteam/config` CHECK_T1 comment | review: a test that uses a host other than `127.0.0.1`, `localhost` or the sandbox database |
| ST-37 | `localBudgetStore.js` exports every function that `budgetStore.js` exports; its only extra exports are `seedSampleBudget` and `clearLocalBudget`. | `frontend/src/lib/budget/localBudgetStore.js` header | archtest: `frontend/src/lib/budget/arch.test.js` compares the export names of both modules |
| ST-38 | Frontend code that catches an error either shows it (toast, inline text) or throws an `Error` with a message; no empty `catch`. | Default style (errors as values) | review: an empty `catch` block or a `catch` that only logs, in a diff under `frontend/src/lib/budget/` or `frontend/src/components/budget/` |
| ST-39 | A test that depends on wall-clock time (sleep, timeout, elapsed time) is `#[ignore]` in Rust and runs only at T3. Exception: a test may wait for a client timeout of 100 to 500 ms against a local listener that never completes its answer, because a slow machine gives the same result later (decisions.md A100). Exception: the test helper may pause 100 ms before it tries a lost database connection again, because the pause decides no result (decisions.md A120). | Tier rules (guardrails) | review: a test with `sleep`, `timeout`, `Instant` or `elapsed` that is not `#[ignore]`, is not a client timeout test in `backend/tests/ynab_client_errors.rs` and is not the pause in `backend/tests/common/mod.rs` |
| ST-40 | Every backend dependency has a licence in the allow list of `backend/deny.toml`. | Registry, Rust row | lint: `cargo deny check licenses` |
| ST-41 | No new crate or npm package is added. `reqwest` moves from `[dev-dependencies]` to `[dependencies]` with the same features. | Q1 decision | review: a change to the dependency tables of `backend/Cargo.toml` or `frontend/package.json` |
| ST-42 | Each sync run stores its outcome (status, error text or report, start and end instant) in `ynab_sync_state` and writes one `info` log line with mode, duration, and counts or error text. A run that panics is a failed run. Two exceptions store nothing: a refused run (`FirstSyncRequired`, `PlanChanged`, `Busy`, `Standby`) and a run cut off by a server stop or crash (decisions.md A52 to A54). | Registry, financial domain (audit trail) | review: a code path in `backend/src/ynab/sync.rs` that ends a run without both writes and is not one of the two exceptions |
| ST-43 | A struct that is stored in `ynab_sync_state.last_report` reads an absent counter as its default. | Registry, data pipelines (schema validated at boundaries); decisions.md A47 | review: a field added to a `*Stats` struct in `backend/src/ynab/apply*.rs` whose struct has no `#[serde(default)]` |

## Precedence

Order: digest > domain safety standard > language standard > default style. No domain safety standard (MISRA, DO-178C, IEC 61508) applies.

| Conflict | Rule that won |
| --- | --- |
| RFC 9457 problem details (registry, Web APIs) against the existing error body `{"error": "..."}` | The existing body (ST-30). Callers depend on it (Hyrum's Law); RFC 9457 is not adopted. |
| Clippy `let_underscore_must_use` (errors as values) against existing `let _ = tokio::signal::ctrl_c().await;` in `backend/src/main.rs` | Review rule ST-14, limited to new sync code. The lint is not enabled. |
| `clippy::unwrap_used` and `clippy::panic` (ST-13) against `unwrap` in integration tests under `backend/tests/` | The lints are crate attributes of the library and binary only (`cfg_attr(not(test))`); integration test crates are outside them. |
| Pure core (ST-11) against `chrono::NaiveDate` in `wire.rs` and `model.rs` | Allowed: `NaiveDate` is a value type; the clock functions (`Utc::now`, `Local::now`) stay forbidden. |
| Transformations over mutation (ST-16) against sequential SQL writes with `.await` in `apply*.rs` | Allowed: a loop that awaits a write is an effect, not a map, filter or fold. |
| Financial domain "decimal arithmetic for money" against integer cents | Integer minor units (`i64` cents, JavaScript integer `Number`) satisfy it; no decimal library is added (ST-41). |
| Financial domain "audit trail for state changes" against scope | Limited to the last run outcome per user plus one log line per run (ST-42). A full history table is not in scope. |
| Default style "no globals" against `frontend/src/lib/budget/budget.js` (`currentMonth(now = new Date())`) | `budget.js` is not in the pure list; new pure code goes to the three new files. |
| ST-15 (no `bool` at a `pub` boundary) against the `full: bool` parameter of `check_currency`, `map_accounts` and `map_categories` committed in M01 and M02 | ST-15. The three functions take `mode: SyncMode` (decisions.md A37); step M10 changes them. |
| ST-07 (S3 required flags) against `Month.categories`, which S3-I397 marks required | `#[serde(default)]` on `Month.categories` (decisions.md A30): an absent array is empty. ST-07 forbids a missing default on an optional field, not a default on a required one. |
| ST-09 archtest (substring match on the whole file) against unit-test names and comments in `wire.rs` | The archtest stays as written (decisions.md A42). Test names and comments in `wire.rs` do not contain `_currency`, `_formatted`, `f32` or `f64`. |
| ST-31 against `invalid value: <database message>`, which `From<sqlx::Error>` in `backend/src/error.rs` sends on the accounts, envelopes, transactions and paycheck routes (Hyrum's Law) | ST-31. The client gets `invalid value`; the status stays 400 (decisions.md Addendum 2026-12-25, Q1). |
| ST-31 against the full database text in `ynab_sync_state.last_error` | Both hold: the full text stays in the table and in the log; `GET /api/sync/ynab` shows `database error` (decisions.md A59). |
| ST-39 (wall-clock tests only at T3) against a timeout that only an ignored test proves (`client.rs`, gap log Y08) | The exception in ST-39: the listener never completes its answer, so only the timeout can end the call (decisions.md A100). |
| ST-39 against the pause of the test helper before it tries a lost connection again | The exception in ST-39: only a lost connection is tried again, and no test checks the time (decisions.md A120). |
| ST-39 against a test that waits until a second update is blocked by a row lock (R-222) | No conflict: the test queries the lock table until the update waits or has ended. It uses no `sleep`, `timeout`, `Instant` or `elapsed`, and no time decides its result. |
| ST-30 against the plain-text answers of axum for a body or query it cannot read | The existing answers stay (Hyrum's Law), and the new budget routes give the same ones (decisions.md A123). `/api/sync/ynab` gives 400 through `ApiError` (`architecture.md` D-43). |
| ST-28 (every entity not applied is counted) against a split part whose parent row is not of kind `normal` | Both hold: the part is not stored and is counted in `transactions.splits_skipped` (decisions.md Addendum third gap revision, Q1). |
| ST-28 against a transfer side whose counterpart does not point back | The exception in ST-28: no counter; the balance check compares each account of the export (decisions.md A133). |
| ST-42 against a run cut off by a server stop or crash | The run stores no outcome; its transaction rolls back and the next scheduled run repeats the work. Shutdown does not wait for a run (decisions.md A54). |
| ST-17 (Rule of Three) against `start_scheduler` in `backend/src/main.rs`, which has one caller | No conflict: R-110 asks for it. As a private function of the binary it is dead code when `serve` does not call it, so Clippy fails (G-31, decisions.md A167). |

## Exceptions

None. No hot path is measured; no local mutation is allowed in a pure module beyond local variables inside one function.
