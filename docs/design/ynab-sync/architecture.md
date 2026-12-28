# ynab-sync: architecture

## Scope

The backend pulls one YNAB plan with one Personal Access Token from the environment, maps its accounts, category groups, categories, transactions (with transfers and splits) and monthly assigned amounts to Altitude rows of one configured user, and applies them in one database transaction: first as a confirmed full replace, then as delta syncs started by the user or by a scheduler. Altitude gains category groups, split transactions and an allocations read API, each with schema, API, offline store and BudgetView support. The YNAB connection is read only; no YNAB write endpoint is called.

## Sources

| Digest items | Determine |
| --- | --- |
| S1-R01, S1-R11, S1-R14, S2-I1, S3-I2, S3-I425 | Bearer header on every request, HTTPS only |
| S1-D03, S1-R49, S1-X01, S1-X02, S1-X12, S1-C02 | One Personal Access Token from the environment; never logged or returned |
| S1-C10, S2-C2, S3-C2, S1-X09 | Base URL `https://api.ynab.com/v1` |
| S1-I73, S1-X33 | Paths use `/plans/{plan_id}` only (A6) |
| S2-I7, S3-I4, S3-I75, S3-I76, S3-I77, S3-I78 | `GET /plans` for plan selection (D-5) |
| S2-I11, S2-I12, S3-I7, S3-D17, S3-I85, S3-I86 to S3-I94 | One `GET /plans/{plan_id}` export per run (A7, D-7); arrays not required |
| S1-I37, S1-I38, S1-R16, S2-R4, S2-I13, S3-I6, S3-R8 | Delta requests with `last_knowledge_of_server` and stored `server_knowledge` |
| S1-I19, S1-R19, S2-I3 | `data` wrapper; null fields |
| S1-I21, S1-I22 to S1-I34, S3-I56 to S3-I60, S1-C11, S1-C18, S1-R21, S1-X15 | Error parsing and texts (A10, D-11); `ErrorResponse` and `ErrorDetail` wire types (D-38); no retry; request budget |
| S1-D12, S1-F02, S1-C12, S1-C13, S2-C3, S3-I67, S3-I69, S3-I66, S3-R22 | Milliunits to cents, currency check (A11, D-30) |
| S1-I36, S1-C17, S3-I247 | Dates stored as given |
| S3-I103 to S3-I113, S3-I121, S3-R25, S3-I136 | Account fields and type mapping (A13) |
| S3-I141 to S3-I146, S3-R27, S3-I147 to S3-I153, S3-I156, S3-I174, S3-R34, S1-I68 | Category groups and categories; hidden, internal, deleted (A16, A19, D-16) |
| S3-I150 | `Category.category_group_name`: the group name of a card payment category when its group is not in the export (D-17) |
| S3-I92, S3-I378, S3-I379, S3-I386, S3-R76, S3-I396, S3-I397, S3-R77, S3-D21 | Month categories `budgeted` to allocations (Q7, D-20); `Month.categories` default (D-38) |
| S3-I93, S3-I245 to S3-I258, S3-I265, S3-R54, S3-I402, S3-D36, S3-D37, S2-R16 | Transaction fields, transfers, deletion (A15, Q4, D-12) |
| S3-I94, S3-I311 to S3-I322, S3-R70, S2-D8, S3-D14, S2-X18, S3-D41, S3-D42 | Subtransactions to split parts (Q5, D-13, D-14) |
| S3-I88, S3-I195, S3-I196, S3-I197, S3-I199, S2-X8, S1-X24 | Payee names and the "Starting Balance" payee (D-3, D-26) |
| S1-R25, S1-X16, S1-X17, S1-X22 | Disclaimer in the sync UI; naming; no third parties (A22) |

Conflicts (`conflicts.md`) that touch this design:

| K | Disposition here |
| --- | --- |
| K2 | Error body parsed leniently: `{"error": {"id", "name", "detail"}}` per S3-I56 to S3-I60; a body that does not parse gives the status only (D-11) |
| K4 | 429 and 403 with id `403.4` give the same text; no retry (D-11) |
| K8, K24 | `cents = milliunits / 10`, half away from zero; plans with `decimal_digits` > 2 refused (A11, D-30) |
| K13 | Resolved by S3; wire types follow S3 schemas |
| K18 | `PlanDetail.accounts` is `#[serde(default)]`; an absent array is empty |
| K20 | Transaction and subtransaction ids are `String`, not `Uuid` |
| K1, K3, K5, K6, K7, K9, K10, K11, K12, K14, K15, K16, K17, K19, K21, K22, K23, K25 | Not used by this design (A2, A6, A7, A24) |

Gaps (no digest item; each is covered by a decision, no fact is assumed):

| Gap | Covered by |
| --- | --- |
| G1: no field links a credit card payment category to its account | D-17 |
| G2: the order of arrays in the plan export is not stated | D-18 |
| G3: no item states that a split parent amount equals the sum of its subtransactions | D-27 |
| G4: no item states which id `transfer_transaction_id` holds when one side of a transfer is a subtransaction | D-13 |
| G5: no item states that a delta export contains an account whose balance changed | D-28 |
| G6: no item states the category of a split parent | D-14 |
| G7: no item states whether a delta export holds all parts of a changed parent, or both sides of a changed transfer (S2-R4, S3-R8) | D-27, D-56, D-57 |

## Constraints

| Constraint | Value |
| --- | --- |
| YNAB request budget | 200 requests per rolling hour per token (S1-C18, S1-R21); a run makes 1 request, 2 when it selects the plan with `GET /plans` |
| YNAB server timeout | 30 s, then 503 (S1-C11) |
| Network in tests | None outside the local machine at T0 and T1 (A23, ST-36) |
| Database | PostgreSQL 16; new tables follow ST-24; migrations `0002`, `0003`, `0004` are new files; `0001_init.sql` does not change (ST-23) |
| Dependencies | No new crate or npm package; `reqwest` 0.12 (`json`, `rustls-tls`, no default features) moves to `[dependencies]` (Q1, ST-41) |
| Runtime image | `gcr.io/distroless/cc-debian12:nonroot` (`backend/Dockerfile`); `rustls-tls` needs no system OpenSSL |
| High availability | The standby backend connects to its own read-only database (`deploy/compose.standby.yml`); writes there fail with SQLSTATE 25006 (`backend/src/error.rs`) |
| Must not change | Every observable behaviour in "Existing public interfaces" not listed as changed; the CSV import, paycheck and manual entry flows on transactions that are not split; offline mode for accounts, envelopes and transactions |
| Feature switch | The sync is off unless `YNAB_TOKEN` and `YNAB_USER_EMAIL` are both set and not empty (A1) |

## Components

| Prefix | Component | Responsibility | Owned files | Kind |
| --- | --- | --- | --- | --- |
| D | Schema | Tables, constraints and aggregate functions; schema tests | `database/migrations/0002_ynab_sync.sql`, `0003_category_groups.sql`, `0004_transaction_splits.sql`; `database/tests/ynab_sync_test.sql`, `category_groups_test.sql`, `transaction_splits_test.sql` | effectful (SQL) |
| Y | YNAB client | HTTP calls to YNAB, response types, error values | `backend/src/ynab/client.rs`, `backend/src/ynab/wire.rs`, `backend/tests/ynab_client*.rs`, `backend/tests/fake_ynab/mod.rs`, `backend/tests/fixtures/ynab/` | `client.rs` effectful; `wire.rs` pure |
| M | Mapping core | YNAB export plus known state to a change set keyed by YNAB ids; money conversion | `backend/src/ynab/money.rs`, `model.rs`, `map.rs`, `map_accounts.rs`, `map_categories.rs`, `map_months.rs`, `map_transactions.rs` | pure |
| S | Sync engine | Load known state, replace, apply change sets through `ynab_links`, run with lock and state, scheduler | `backend/src/ynab/mod.rs`, `apply.rs`, `apply_accounts.rs`, `apply_categories.rs`, `apply_months.rs`, `apply_transactions.rs`, `sync.rs`, `scheduler.rs`; `backend/tests/ynab_links.rs`, `backend/tests/ynab_apply*.rs`, `backend/tests/ynab_sync*.rs`, `backend/tests/ynab_scheduler.rs` | effectful |
| R | Sync routes and configuration | Environment, `Secret`, `ApiError` (`Upstream`, database error texts), `/api/sync/ynab`, scheduler start, deploy wiring, backend README | `backend/src/config.rs`, `backend/src/main.rs`, `backend/src/error.rs`, `backend/src/lib.rs`, `backend/src/routes/sync.rs`, `backend/src/routes/mod.rs` (sync routes), `backend/README.md`, `deploy/compose.yml`, `deploy/compose.standby.yml`, `deploy/.env.example`, `deploy/.env.standby.example`, `backend/tests/sync_api.rs`, `backend/tests/sync_e2e.rs`, `backend/tests/error_text.rs` | effectful |
| B | Budget API | Category groups, envelope `group_id`, allocations read, split transactions | `backend/src/routes/budget.rs`, `backend/src/routes/mod.rs` (budget routes), `backend/tests/budget_groups.rs`, `budget_allocations.rs`, `budget_splits.rs` | effectful |
| F | Frontend budget | Pure helpers, cloud and local stores, sync store, BudgetView, forms, sync panel | `frontend/src/lib/budget/budget.js`, `splits.js`, `groups.js`, `allocations.js`, `budgetStore.js`, `localBudgetStore.js`, `syncStore.js`, their tests; `frontend/src/components/budget/BudgetView.jsx`, `BudgetForms.jsx`, `formStyles.js`, `SplitEditor.jsx`, `SyncPanel.jsx`, their tests; `frontend/src/components/Heatmap.jsx`, its test, its classes in `frontend/src/theme/base.css` (D-61) | `splits.js`, `groups.js`, `allocations.js` pure; the rest effectful |
| T | Test tools | Start of the shared sandbox database container; connections of the backend tests to it | `sandbox/run.sh`, `sandbox/run-test.sh`, `sandbox/test-db.sh`, `sandbox/entrypoint.sh`, `sandbox/README.md`, `backend/tests/common/mod.rs`, `backend/tests/common_connect.rs` | effectful |
| Z | Guardrails | Lints, architecture tests, CI jobs | `backend/src/lib.rs` and `backend/src/main.rs` (lint attributes), `backend/tests/arch.rs`, `backend/deny.toml`, `frontend/src/lib/budget/arch.test.js`, `.github/workflows/ci.yml` | n/a |

## Interfaces

### Environment (R, public, read by `altitude-backend serve`)

| Variable | Default | Meaning |
| --- | --- | --- |
| `YNAB_TOKEN` | unset | Personal Access Token. Empty is unset. Held in `Secret`. |
| `YNAB_USER_EMAIL` | unset | Email of the one Altitude user who syncs; compared without regard to case. Empty is unset. |
| `YNAB_PLAN_ID` | unset | Plan id. Unset: the first sync selects the plan with `GET /plans` (D-5). |
| `YNAB_SYNC_INTERVAL_MINUTES` | `30` | Scheduler interval. `0` turns the scheduler off. Valid: `0` or `5` to `1440`; any other value stops `serve` at start with `YNAB_SYNC_INTERVAL_MINUTES must be 0 or 5..1440`. |

### HTTP endpoints (R and B, public, under `/api`, Bearer access token)

| Method and path | Body | Success | Errors |
| --- | --- | --- | --- |
| `GET /sync/ynab` | | 200 `SyncStatus` | 404 `not found` when the sync is off, the sync user does not exist, or the caller is not the sync user |
| `POST /sync/ynab` | Required: `{}` or `{"replace": bool}`; `{}` means `false` | 200 `SyncReport` | 404 as above, before the body is read; 400 any other body (D-43); 409 first sync required, busy, plan changed; 500 `internal error` database failure or panic; 502 YNAB, YNAB-data or plan-selection failure; 503 standby |
| `GET /category-groups` | | 200 rows, order `sort_order, created_at` | |
| `POST /category-groups` | `{name, sort_order?, archived?}` | 201 row | |
| `PATCH /category-groups/{id}` | any of `name`, `sort_order`, `archived` | 200 row | 404 |
| `GET /allocations?month=YYYY-MM` | | 200 `[{envelope_id, month, amount_cents}]`, order `envelope_id` | 400 `month must be YYYY-MM` |

`SyncStatus`:

```json
{"plan_id": "<text>|null", "plan_name": "<text>|null", "first_sync_done": true,
 "interval_minutes": 30,
 "last_run": null | {"started_at": "<RFC 3339 UTC>", "finished_at": "<RFC 3339 UTC>",
                     "status": "ok" | "error", "error": "<text>|null", "report": "<SyncReport>|null"}}
```

`SyncReport`:

```json
{"mode": "replace" | "delta", "plan_id": "<text>", "plan_name": "<text>", "server_knowledge": 0,
 "accounts":     {"upserted": 0, "archived": 0, "unknown_types": ["<type>"]},
 "categories":   {"groups_upserted": 0, "groups_archived": 0, "envelopes_upserted": 0,
                  "envelopes_archived": 0, "skipped_internal": 0},
 "months":       {"allocations_upserted": 0, "allocations_deleted": 0, "skipped": 0},
 "transactions": {"upserted": 0, "deleted": 0, "skipped": 0, "transfer_counterparts": 0,
                  "splits_upserted": 0, "splits_deleted": 0, "splits_skipped": 0,
                  "split_sum_mismatches": 0, "payees_upserted": 0, "payees_deleted": 0},
 "rounded_amounts": 0,
 "balance_differences": [{"account_id": "<uuid>", "name": "<text>", "altitude_cents": 0, "ynab_cents": 0}]}
```

`last_run.error` is the stored text, except a stored database error, which `GET` shows as `database error` (D-44). A report without a counter of a later version is read with that counter at its default (D-47).

Category group row: `{id, user_id, name, sort_order, archived, created_at}`. Split part (in `splits` of a transaction row): `{id, amount_cents, envelope_id, transfer_account_id, payee, note, sort_order}`.

### Schema (D, consumed by S and B)

```sql
-- 0002_ynab_sync.sql
create table ynab_links (
  user_id uuid not null references users (id) on delete cascade,
  kind text not null check (kind in ('account','category_group','category','transaction','subtransaction')),
  ynab_id text not null,
  altitude_id uuid not null,
  payee_ynab_id text,
  primary key (user_id, kind, ynab_id));
create index ynab_links_altitude_idx on ynab_links (user_id, altitude_id);
create table ynab_payees (
  user_id uuid not null references users (id) on delete cascade,
  ynab_id text not null, name text not null, primary key (user_id, ynab_id));
create table ynab_sync_state (
  user_id uuid primary key references users (id) on delete cascade,
  plan_id text, plan_name text, server_knowledge bigint,
  last_started_at timestamptz, last_finished_at timestamptz,
  last_status text check (last_status in ('ok','error')), last_error text, last_report jsonb,
  updated_at timestamptz not null default now());

-- 0003_category_groups.sql
create table category_groups (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references users (id) on delete cascade,
  name text not null, sort_order int not null default 0,
  archived boolean not null default false, created_at timestamptz not null default now(),
  unique (id, user_id));
alter table envelopes add column group_id uuid,
  add foreign key (group_id, user_id) references category_groups (id, user_id) on delete set null (group_id);

-- 0004_transaction_splits.sql
alter table transactions add constraint transactions_id_user_key unique (id, user_id);
create table transaction_splits (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references users (id) on delete cascade,
  transaction_id uuid not null, amount_cents bigint not null,
  envelope_id uuid, transfer_account_id uuid, payee text, note text,
  sort_order int not null default 0, created_at timestamptz not null default now(),
  foreign key (transaction_id, user_id) references transactions (id, user_id) on delete cascade,
  foreign key (envelope_id, user_id) references envelopes (id, user_id) on delete set null (envelope_id),
  foreign key (transfer_account_id, user_id) references accounts (id, user_id) on delete cascade);
create index transaction_splits_user_tx_idx on transaction_splits (user_id, transaction_id);
-- budget_monthly_totals(p_user): kind='normal' rows without parts, plus parts of kind='normal'
--   parents whose transfer_account_id is null, grouped by (envelope_id, month of the parent date).
-- budget_account_totals(p_user): as 0001, plus -amount_cents of every part with
--   transfer_account_id on that account.
```

### Backend modules (Y, M, S, R; crate-public through `altitude_backend::ynab`)

```rust
// config.rs (R)
pub const YNAB_BASE_URL: &str = "https://api.ynab.com/v1";   // the only copy under src (ST-02)
pub struct Secret(String);                 // Clone; Debug prints "Secret(***)"; fn new(&str), fn expose(&self) -> &str
pub struct YnabConfig { pub token: Secret, pub user_email: String, pub plan_id: Option<String>,
                        pub interval_minutes: u32, pub base_url: String, pub timeout: std::time::Duration } // Clone, Debug
impl YnabConfig {                          // base_url = YNAB_BASE_URL, timeout = 60 s; None: sync off (R-099)
  pub fn from_values(token: Option<String>, user_email: Option<String>, plan_id: Option<String>,
                     interval: Option<String>) -> anyhow::Result<Option<Self>>;
}
pub struct Config { /* existing fields */ pub ynab: Option<YnabConfig> } // for_tests(): ynab = None
pub fn scheduler_period(config: &Config) -> Option<std::time::Duration>;  // interval_minutes * 60 s; None: sync off or 0 (R03)

// main.rs (R), private: spawns `run_every`; `serve` calls it after the migrations; None: no scheduler (D-73, R03)
fn start_scheduler(pool: PgPool, config: &Config) -> Option<tokio::task::JoinHandle<()>>;

// error.rs (R)
ApiError::Upstream(String)                  // 502, body {"error": text}
//   From<sqlx::Error>, SQLSTATE 23514, 23502, 22P02, 22007, 22008, 22003: 400 `invalid value`; the database
//   message goes to one `warn` log line (R06, D-42). Every other mapping is unchanged.

// ynab/wire.rs (Y, pure). serde `Deserialize` types; each derives Debug, Clone, PartialEq.
//   Field names are the S3 property names; the JSON key `type` is the field `r#type` (A29).
//   `Option<_>` fields carry #[serde(default)]; every other field is required (ST-07, A30).
//   Fields not listed are not modelled (A31): Payee.categorization, Payee.default_category_id,
//   every *_formatted and *_currency field (ST-09), goal, note and debt fields.
pub struct PlanExport    { pub plan: PlanDetail, pub server_knowledge: i64 }   // the inner `data` object
pub struct PlanDetail    { pub id: String, pub name: String, pub currency_format: Option<CurrencyFormat>,
                           pub accounts: Vec<Account>, pub payees: Vec<Payee>,
                           pub category_groups: Vec<CategoryGroup>, pub categories: Vec<Category>,
                           pub months: Vec<Month>, pub transactions: Vec<Transaction>,
                           pub subtransactions: Vec<SubTransaction> }           // arrays #[serde(default)] (K18)
pub struct CurrencyFormat { pub iso_code: String, pub example_format: String, pub decimal_digits: i32,
                           pub decimal_separator: String, pub symbol_first: bool, pub group_separator: String,
                           pub currency_symbol: String, pub display_symbol: bool }
pub struct Account       { pub id: String, pub name: String, pub r#type: String, pub on_budget: bool,
                           pub closed: bool, pub balance: i64, pub cleared_balance: i64,
                           pub uncleared_balance: i64, pub transfer_payee_id: Option<String>, pub deleted: bool }
                           // cleared_balance and uncleared_balance are parsed and not read (A31)
pub struct Payee         { pub id: String, pub name: String, pub transfer_account_id: Option<String>,
                           pub deleted: bool, pub hidden: bool }
pub struct CategoryGroup { pub id: String, pub name: String, pub hidden: bool, pub internal: bool, pub deleted: bool }
pub struct Category      { pub id: String, pub category_group_id: String, pub name: String, pub hidden: bool,
                           pub internal: bool, pub budgeted: i64, pub activity: i64, pub balance: i64,
                           pub deleted: bool }                                  // plan and month categories
                           // M17 adds pub category_group_name: Option<String> (S3-I150)
pub struct Month         { pub month: NaiveDate, pub income: i64, pub budgeted: i64, pub activity: i64,
                           pub to_be_budgeted: i64, pub age_of_money: Option<i32>, pub deleted: bool,
                           pub categories: Vec<Category> }                      // categories #[serde(default)] (A30)
pub struct Transaction   { pub id: String, pub date: NaiveDate, pub amount: i64, pub memo: Option<String>,
                           pub cleared: String, pub approved: bool, pub account_id: String,
                           pub payee_id: Option<String>, pub category_id: Option<String>,
                           pub transfer_account_id: Option<String>, pub transfer_transaction_id: Option<String>,
                           pub deleted: bool }
pub struct SubTransaction { pub id: String, pub transaction_id: String, pub amount: i64, pub memo: Option<String>,
                           pub payee_id: Option<String>, pub category_id: Option<String>,
                           pub transfer_account_id: Option<String>, pub transfer_transaction_id: Option<String>,
                           pub deleted: bool }
pub struct PlanSummary   { pub id: String, pub name: String }
pub struct ErrorDetail   { pub id: String, pub name: String, pub detail: String }   // S3-I57 to S3-I60
pub struct ErrorResponse { pub error: ErrorDetail }                             // S3-I56; added in Y03 (A32)
//   A non-2xx body that does not parse as ErrorResponse gives the status only (D-11, K2).
//   A body that does not match PlanExport or PlanSummary gives a serde error; the client maps it to
//   YnabError::Parse (A33).

// ynab/client.rs (Y)
pub struct YnabClient;                                          // holds reqwest::Client, base_url, Secret
impl YnabClient {
  pub fn new(cfg: &YnabConfig) -> Result<Self, YnabError>;
  pub async fn get_plan(&self, plan_id: &str, last_knowledge: Option<i64>) -> Result<PlanExport, YnabError>;
  pub async fn list_plans(&self) -> Result<Vec<PlanSummary>, YnabError>;   // Y04
}
pub enum YnabError { Http { status: u16, id: Option<String>, name: Option<String>, detail: Option<String> },
                     Timeout { secs: u64 }, Transport(String), TooLarge, Parse(String) }    // Display: D-11 texts
//   Committed in Y02: Http { status }, Transport, Parse. Y03 adds id, name, detail; Y08 adds Timeout, TooLarge.
//   Parse(String) holds the serde text; Display is `YNAB response not understood: <serde text>`.
//   The serde text after the prefix is not part of the contract (A33).
//   Non-2xx answer: a timeout gives Timeout, a body over the limit TooLarge, any other unreadable body Http with
//   the status only. A 2xx `/plans` body without `plans` gives Parse (S3-I75). `secs` is whole seconds, cut.

// ynab/money.rs (M, pure)
pub fn cents_from_milliunits(m: i64) -> (i64, bool);           // (cents, rounded)
pub fn check_currency(f: Option<&CurrencyFormat>, mode: SyncMode) -> Result<(), MapError>;
//   decimal_digits > 2: CurrencyDigits in both modes; None: CurrencyUnknown in Replace, Ok in Delta (D-30).
//   M01 committed `full: bool`; M10 changes it to `mode: SyncMode` (D-37).

// ynab/model.rs (M, pure)
pub struct Month(String);                                       // "YYYY-MM"; field private
impl Month {
  pub fn from_ynab(value: &str) -> Result<Month, MapError>;     // "YYYY-MM-01", month 01..12, else BadMonth(value)
  pub fn as_str(&self) -> &str;                                 // "YYYY-MM"; added in M09 (A35)
}                                                               // derives Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord
pub enum LinkKind { Account, CategoryGroup, Category, Transaction, Subtransaction }
//   fn as_str(self) -> &'static str: "account", "category_group", "category", "transaction",
//   "subtransaction" (the ynab_links.kind check values); derives Debug, Clone, Copy, PartialEq, Eq, Hash
pub enum SyncMode { Replace, Delta }                            // derives Debug, Clone, Copy, PartialEq, Eq
pub struct Known { pub payees: HashMap<String, String>,         // YNAB payee id -> name
                   pub subtransaction_ids: HashSet<String>,
                   pub payment_categories: HashMap<String, String> } // YNAB category id -> YNAB account id of each
//   envelope of kind payment whose category and account are linked; Default. M18 adds it.
//   Committed in M01 and S15: `credit_accounts` (account name -> YNAB account id); M20 removes it (D-55).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum MapError { CurrencyDigits { iso: String, digits: i32 }, CurrencyUnknown, BadMonth(String) }
//   Display: "YNAB plan currency {iso} uses {digits} decimal digits; Altitude supports at most 2",
//   "YNAB plan currency format is unknown", "YNAB month not understood: {0}"; numbers in plain decimal.

// ynab/map_accounts.rs (M, pure); record and *Changes types derive Debug, Clone, PartialEq
pub enum AccountKind { Checking, Savings, Cash, Credit }        // Debug, Clone, Copy, PartialEq, Eq
//   fn as_str(self) -> &'static str: "checking", "savings", "cash", "credit" (accounts.kind); added in M10 (A39)
pub struct AccountRecord { pub ynab_id: String, pub name: String, pub kind: AccountKind, pub on_budget: bool,
                           pub archived: bool, pub ynab_balance_cents: i64, pub sort_hint: Option<i32> }
pub struct AccountChanges { pub records: Vec<AccountRecord>, pub unknown_types: Vec<String>, pub rounded: u32 } // Default
pub fn map_accounts(plan: &PlanDetail, mode: SyncMode) -> AccountChanges;   // M10 replaces `full: bool` (D-37)

// ynab/map_categories.rs (M, pure)
pub enum EnvelopeKind { Normal, Payment }                       // as_str: "normal", "payment" (envelopes.kind)
pub struct GroupRecord { pub ynab_id: String, pub name: String, pub archived: bool, pub sort_hint: Option<i32> }
pub struct EnvelopeRecord { pub ynab_id: String, pub name: String, pub group_ynab_id: Option<String>,
                            pub kind: EnvelopeKind, pub linked_account_ynab_id: Option<String>,
                            pub archived: bool, pub sort_hint: Option<i32> }
pub struct CategoryChanges { pub groups: Vec<GroupRecord>, pub envelopes: Vec<EnvelopeRecord>,
                             pub skipped_internal: u32, pub rounded: u32 }  // Default; rounded stays 0 (no amount)
pub fn map_categories(plan: &PlanDetail, known: &Known, mode: SyncMode) -> CategoryChanges;  // D-37

// ynab/map_months.rs (M, pure)
pub struct AllocationRecord { pub month: Month, pub category_ynab_id: String, pub amount_cents: i64 }
pub struct AllocationDelete { pub month: Month, pub category_ynab_id: String }
pub struct MonthChanges { pub upserts: Vec<AllocationRecord>, pub deletes: Vec<AllocationDelete>,
                          pub deleted_months: Vec<Month>, pub rounded: u32 }  // Default
pub fn map_months(plan: &PlanDetail) -> Result<MonthChanges, MapError>;
//   Passes Month.month formatted as "YYYY-MM-DD" to Month::from_ynab (A34).

// ynab/map_transactions.rs (M, pure)
pub enum TxKind { Normal, Transfer, Starting }                  // as_str: "normal", "transfer", "starting" (transactions.kind)
pub struct TransactionRecord { pub ynab_id: String, pub other_ynab_id: Option<String>,
                               pub account_ynab_id: String, pub date: NaiveDate, pub amount_cents: i64,
                               pub payee: Option<String>, pub payee_ynab_id: Option<String>,
                               pub note: Option<String>, pub category_ynab_id: Option<String>,
                               pub transfer_account_ynab_id: Option<String>, pub kind: TxKind, pub cleared: bool,
                               pub only_side: Option<PairSide> }       // added in M16 (D-57)
pub enum PairSide { Kept, Other }                               // Debug, Clone, Copy, PartialEq, Eq
//   only_side: Some(Kept) or Some(Other) names the one side of a pair that is live in the export; None for a pair
//   with both sides live, a transfer without a counterpart id, and a record that is not a transfer.
pub struct SplitRecord { pub ynab_id: String, pub parent_ynab_id: String, pub amount_cents: i64,
                         pub category_ynab_id: Option<String>, pub transfer_account_ynab_id: Option<String>,
                         pub payee: Option<String>, pub payee_ynab_id: Option<String>,
                         pub note: Option<String>, pub sort_hint: Option<i32> }   // Some(index) per R-058;
                                                                // the apply step does not read it (D-56)
pub struct PayeeRecord { pub ynab_id: String, pub name: String }
pub struct TransactionChanges { pub upserts: Vec<TransactionRecord>, pub deletes: Vec<String>,
                                pub splits: Vec<SplitRecord>, pub split_deletes: Vec<String>,
                                pub payees: Vec<PayeeRecord>, pub payee_deletes: Vec<String>,
                                pub transfer_counterparts: u32,  // added in M12
                                pub rounded: u32 }               // Default
pub fn map_transactions(plan: &PlanDetail, known: &Known) -> TransactionChanges;
//   Records keep export order. Ids in `deletes`, `split_deletes`, `payee_deletes` are YNAB ids. `deletes` also
//   holds the id of each counterpart of a split part (D-13).
//   Kind enums give the DB value through as_str (ST-15); the apply files use it.

// ynab/map.rs (M, pure)
pub struct ChangeSet { pub plan_id: String, pub plan_name: String, pub server_knowledge: i64,
  pub accounts: AccountChanges, pub categories: CategoryChanges, pub months: MonthChanges,
  pub transactions: TransactionChanges }                        // Debug, Clone, PartialEq
pub fn map_plan(export: &PlanExport, known: &Known, mode: SyncMode) -> Result<ChangeSet, MapError>;
//   check_currency(format, mode) first (D-30), then accounts, categories, months, transactions; first error stops.
impl ChangeSet { pub fn rounded(&self) -> u32 }

// ynab/apply.rs and apply_*.rs (S); `conn` is the one transaction of the run (ST-26)
pub async fn load_known(conn: &mut PgConnection, user: Uuid) -> Result<Known, sqlx::Error>;
pub async fn replace_all(conn: &mut PgConnection, user: Uuid) -> Result<(), sqlx::Error>;
pub async fn link_get(conn, user, kind: LinkKind, ynab_id: &str) -> Result<Option<Uuid>, sqlx::Error>;
pub async fn link_set(conn, user, kind: LinkKind, ynab_id: &str, altitude_id: Uuid, payee: Option<&str>) -> Result<(), sqlx::Error>;
//   On an existing key link_set overwrites altitude_id and payee_ynab_id.
pub async fn apply(conn, user, cs: &ChangeSet) -> Result<ApplyStats, sqlx::Error>;
pub struct ApplyStats { pub accounts: AccountStats, pub categories: CategoryStats,
                        pub months: MonthStats, pub transactions: TransactionStats }
//   ApplyStats and the *Stats structs derive Debug, Clone, Default, PartialEq, Serialize, Deserialize; field names are
//   the SyncReport keys, counters u32. CategoryStats, MonthStats and TransactionStats are empty until their apply
//   steps, which add the fields and #[serde(default)] on the struct (D-47).
pub struct AccountStats { pub upserted: u32, pub archived: u32, pub unknown_types: Vec<String> }
//   `archived` counters count every applied record with archived=true, new or updated; unknown_types is copied
//   from the mapping (D-46).
// apply_transactions::apply order (D-54): payees, transaction deletes, transaction upserts, split deletes, deletes
//   of parts without a link (S34, D-64), split upserts, payee renames; then split_sum_mismatches is counted from the database (D-27).
// apply_accounts::apply, apply_categories::apply, apply_months::apply, apply_transactions::apply:
//   (conn, user, &XChanges) -> Result<XStats, sqlx::Error>

// ynab/sync.rs (S)
pub enum SyncError { FirstSyncRequired, Busy, PlanChanged { stored: String, wanted: String }, Standby,   // refused
                     Ynab(YnabError), Map(MapError), Plan(String), Db(sqlx::Error), Internal }           // failed
//   Debug, thiserror. Display: FirstSyncRequired `first sync replaces all budget data: send {"replace": true}`;
//   Busy `a sync is already running`; PlanChanged `YNAB_PLAN_ID changed from <stored> to <wanted>: send
//   {"replace": true}`; Standby `the server is a read-only standby`; Ynab, Map: the inner text; Plan: the R-088
//   text; Db `database error: <sqlx text>`; Internal `internal error` (added in S23, D-45).
//   The committed variant NotConfigured (404 for a replace without YNAB_PLAN_ID) is removed in S11.
//   A refused run stores nothing; a failed run stores its Display text (D-44).
pub struct SyncReport { pub mode: SyncMode, pub plan_id: String, pub plan_name: String, pub server_knowledge: i64,
                        pub stats: ApplyStats, pub rounded_amounts: u32,          // stats: #[serde(flatten)]
                        pub balance_differences: Vec<BalanceDifference> }         // Debug, Clone, PartialEq, serde both ways
pub struct BalanceDifference { pub account_id: Uuid, pub name: String, pub altitude_cents: i64, pub ynab_cents: i64 }
pub struct SyncStatus { pub plan_id: Option<String>, pub plan_name: Option<String>, pub first_sync_done: bool,
                        pub interval_minutes: u32, pub last_run: Option<LastRun> }   // Debug, Clone, PartialEq, Serialize
pub struct LastRun { pub started_at: DateTime<Utc>, pub finished_at: DateTime<Utc>, pub status: String,
                     pub error: Option<String>, pub report: Option<SyncReport> }     // instants in whole microseconds (D-48)
pub async fn sync_user(pool: &PgPool, cfg: &YnabConfig) -> Result<Option<Uuid>, sqlx::Error>;
pub async fn run_sync(pool: &PgPool, cfg: &YnabConfig, user: Uuid, mode: SyncMode) -> Result<SyncReport, SyncError>;
pub async fn status(pool: &PgPool, cfg: &YnabConfig, user: Uuid) -> Result<SyncStatus, sqlx::Error>;

// ynab/scheduler.rs (S)
pub enum Tick { Ran(Result<SyncReport, SyncError>), Skipped(SkipReason) }
pub enum SkipReason { Standby, NoUser, FirstSyncNotDone, Busy }
pub async fn tick(pool: &PgPool, cfg: &YnabConfig) -> Tick;     // PlanChanged is Ran(Err(PlanChanged)), logged at warn
pub async fn run_every(pool: PgPool, cfg: YnabConfig, period: std::time::Duration); // tokio interval, first tick after
//   one period, never returns; period > 0; `start_scheduler` in main.rs spawns it with `scheduler_period` (D-73)
```

### Test helper (T, `backend/tests/common/mod.rs`)

```rust
// Calls `connect` until it gives a value or an error that is not a lost connection; at most 6 calls (D-69).
// `place` names the caller in the printed line: "connect", "pool" or "drop_db".
pub async fn retry_lost<T, F, Fut>(place: &str, connect: F) -> Result<T, sqlx::Error>
where F: FnMut() -> Fut, Fut: Future<Output = Result<T, sqlx::Error>>;
// A pool of 4 connections that are all open, each opened through `retry_lost("pool", ..)` (D-71).
pub async fn full_pool(options: PgConnectOptions) -> PgPool;
```

`new_database(url)`, `DbGuard::drop_db(pool)`, `admin_url()` and `superuser_url()` keep their signatures. `new_database` returns a pool of `full_pool`.

### Frontend modules (F, module exports)

| Module | Exports |
| --- | --- |
| `lib/budget/splits.js` | `expandSplits(transactions)` -> rows, one per part for split rows (part kind `transfer` when the part has `transfer_account_id`); a part row guarantees only the R-126 fields; `splitError(amountCents, splits)` -> the D-15 count text, else the D-15 sum text, else `null`; `splits` is an array, `null` and `undefined` are outside the contract; the D-15 parent texts are not its task (R-122, R-133) |
| `lib/budget/groups.js` | `groupEnvelopeRows(rows, groups)` -> `[{group: {id, name} \| null, rows}]` (D-29) |
| `lib/budget/allocations.js` | `indexAllocations(rows)` -> `Map(envelope_id -> amount_cents)`; `barReference({limitCents, allocationCents, baselineCents})` -> `{cents, source: "limit" \| "assigned" \| "avg"} \| null` (D-21) |
| `lib/budget/budgetStore.js`, `lib/budget/localBudgetStore.js` | new: `listCategoryGroups(userId)`, `createCategoryGroup(userId, group)`, `updateCategoryGroup(id, patch)`, `listAllocations(userId, month)`; changed: `createTransaction` and `updateTransaction` accept `splits`; `listMonth` rows carry `splits`; the local store checks as the server does (D-15) |
| `lib/budget/syncStore.js` | `getSyncStatus()` -> `SyncStatus \| null` (404 -> `null`); `runSync({replace})` -> `SyncReport` |
| `components/budget/SyncPanel.jsx` | `SyncPanel({C, font, onSynced, onToast})`; reads the status itself on mount and after each run; `onSynced(report)` after a successful run only, return value not used; `onToast(text)` after a failed run or a failed status read; one run at a time (D-50 to D-52) |
| `lib/budget/budget.js` | changed: `balanceDelta(accountId, t)` also counts `-amount_cents` of each part in `t.splits` with `transfer_account_id` on that account; a row without the key `splits` gives the same result as before (D-63) |
| `components/budget/formStyles.js` | `fieldStyle(C, font)`, `smallBtn(C, font)`, moved from `BudgetForms.jsx`, which exports both again (D-70) |
| `components/budget/SplitEditor.jsx` | `SplitEditor({C, font, amountCents, envelopes, accounts, value, onChange})`; `value` is the array of parts, `onChange(parts)` gets the new array; the sign on show is that of `amountCents` (0 counts as an inflow); a new part is `{amount_cents: 0, envelope_id: null, transfer_account_id: null}`; it shows no `splitError` text |
| `components/budget/BudgetForms.jsx` | changed: the `onSave` value of `TransactionForm` can hold `splits` (D-66, D-67) |

### Existing public interfaces and what callers observe

| Interface | Observable today | Change |
| --- | --- | --- |
| `GET /api/envelopes` | Array of `{id, user_id, name, icon, kind, linked_account_id, sort_order, archived, limit_cents, created_at}`; order `sort_order, created_at` | Rows gain `group_id` (D-16) |
| `POST /api/envelopes`, `PATCH /api/envelopes/{id}` | Partial body; `null` clears `icon`, `linked_account_id`, `limit_cents`; unknown fields ignored; foreign key error 400 `unknown reference` | Accept `group_id`; `null` clears it (D-16) |
| `GET /api/transactions` (3 filters) | Rows `{id, user_id, account_id, date, amount_cents, payee, note, envelope_id, transfer_account_id, kind, cleared, import_hash, created_at}`; `month` order `date desc, created_at desc`; `kind=starting` and `account_id&through` unordered; 400 `month must be YYYY-MM`, 400 `give month, or kind=starting, or account_id and through`; the month also accepts padded or signed forms such as `2026- 3` | Every row gains `splits` (D-15); `account_id&through` also returns split rows with a transfer part to that account (D-63); the accepted month forms stay |
| `POST /api/transactions` | 201 row; defaults `kind` `normal`, `cleared` false | Accepts `splits`; `[]` or `null` means not split; 400 split texts (D-15); parts get new ids and their position as `sort_order` (D-65) |
| `PATCH /api/transactions/{id}` | Partial; `null` clears nullable fields; 404 | Accepts `splits` (array replaces; `[]` or `null` removes); a split row refuses a change that breaks D-15 (D-15) |
| `DELETE /api/transactions/{id}` | 204; 404 | Parts are deleted with the parent (D-14) |
| `POST /api/transactions/import` | `{inserted, skipped}`; at most 1000 rows; all or nothing; unknown fields ignored | none: `splits` in a row is ignored as an unknown field |
| `DELETE /api/accounts/{id}/transactions` | `{deleted}` = parent rows removed | none |
| `GET /api/budget/monthly-totals` | `[{envelope_id, month, total_cents}]`, unordered, `kind='normal'` only | A row with parts counts its parts by part envelope (D-14) |
| `GET /api/budget/account-totals` | `[{account_id, total_cents}]`, both ends of `kind='transfer'` | Parts with `transfer_account_id` count on that account (D-14) |
| Error body | `{"error": "<text>"}`; statuses 400, 401, 403, 404, 409, 500, 503; a value that the database refuses gives 400 `invalid value: <database message>` on the account, envelope, transaction and paycheck routes; a body or query that axum cannot read gets axum's status and plain text (422 for a missing field or a wrong type) | 502 added, used only by `/api/sync/ynab` (D-11); the 400 text becomes `invalid value` (D-42) |
| `POST /api/sync/ynab` with `{"replace": true}` and `YNAB_PLAN_ID` unset | 404 `not found` (landed skeleton) | Selects the plan (R-088); 502 with the R-088 text when that fails (D-5) |
| `/paycheck` after a replace sync | `splits` keeps the ids of deleted accounts (landed skeleton) | `splits` is `[]`; `payee`, `start_date` and `pay_days` stay (D-6) |
| `altitude-backend serve` | Starts with the existing variables | New optional variables; unchanged when they are unset (A1) |
| SQL `budget_monthly_totals`, `budget_account_totals` | Signatures `(p_user uuid)`; columns as above | Bodies replaced in `0004` (D-14); signatures unchanged |
| `budgetStore.js` / `localBudgetStore.js` | Function names, argument order, row shapes; `listMonth` sort; `monthlyTotals`/`accountTotals` grouping | New functions; rows carry `splits`; local totals count parts (D-14, D-24); `accountRowsThrough` also returns split rows with a transfer part to that account (D-63) |
| Starting balance after a CSV import with a running balance | Balance of the file minus the `balanceDelta` of the rows of `accountRowsThrough` that are not `starting` | Transfer parts to the account count; the same result for accounts without them (D-63) |
| BudgetView over-limit toast | After a save, one toast when the envelope of the saved row is over its limit | After a save of a split row: the envelope of each part (D-68) |
| `TransactionForm` | Kinds `Spending / income` and `Transfer`; one envelope; `onSave` value without `splits` | Button `Split` and the split editor for kind `normal` (D-66); `splits` in the value only when the parts changed (D-67) |
| BudgetView "By envelope" list | Flat list ordered by spent, descending; reference label `limit $x` or `avg $x` | Grouped by category group (D-29); label `assigned $x` added (D-21) |
| BudgetView month and error screen | A late answer for another month replaces the transactions on show; the error screen stays after a successful `Try again` | Only an answer for the month on show changes the screen (D-50); a successful reload clears the error screen (D-62) |
| Help text of `EnvelopeManager` | A blank limit falls back to the trailing three-month average | A blank limit uses the amount assigned for the month, or the average when there is none (D-21, R-224) |
| `SyncPanel` report lines | 11 counters | `Split parts deleted` added as the ninth of 12 (D-53, R-176) |
| `sandbox/run.sh` | Prints `ready: <URL>`, exit 0; not ready after 30 s: container log on standard error, exit 1; one failed `pg_isready` removes and recreates the container; `--fresh` starts with empty data; the server allows 100 connections | A running container is removed only with `--fresh` (D-60); a new container allows 300 connections (D-71) |
| `Heatmap` | One 12 px square per day with the tooltip `<n> on <date>`; month and weekday labels; legend | none visible; the cells get their look from CSS classes (D-61) |
| BudgetView header buttons | Paycheck, Envelopes, Accounts, Import CSV, Add (cloud and local) | Cloud mode with sync on adds `Sync` (D-23) |

## Decisions

| D-n | Decision | Alternative rejected | Reason |
| --- | --- | --- | --- |
| D-1 | Backend code in `backend/src/ynab/` split by layer and by entity area (`map_*.rs`, `apply_*.rs`); the walking skeleton creates every area file, the later chains fill them. | One `ynab.rs` file | Parallel chains own separate files. |
| D-2 | Links in `ynab_links (user_id, kind, ynab_id) -> altitude_id`, plus `payee_ynab_id` for transaction and subtransaction links; no foreign key on `altitude_id`. | `ynab_id` columns on each table | Existing `select *` outputs stay unchanged (A18). |
| D-3 | Payee names in `ynab_payees`; transactions get the name from it. | Payee name per transaction from the export | `TransactionSummaryBase` has `payee_id` and no payee name (S3-I245); deltas leave out payees that did not change. |
| D-4 | One `ynab_sync_state` row per user: plan, `server_knowledge` (null until the first sync commits), last run outcome. | State in `app_state` JSON | `app_state` is the client's workspace; last write wins there. |
| D-5 | Plan: `YNAB_PLAN_ID` when set; else the first sync calls `GET /plans` and requires exactly one plan. The stored plan id is used after that; a different `YNAB_PLAN_ID` gives 409 until a replace sync. | Always `GET /plans`; `default` or `last-used` | Fewer requests; A5 excludes `default` and `last-used`. |
| D-6 | `POST {"replace": true}` is accepted at any time. It deletes the user's transactions (parts by cascade), allocations, envelopes, category groups, accounts, `ynab_links` and `ynab_payees`, sets `paychecks.splits` to `[]` (payee and pay days stay; the tick box names it), then imports the full export. A sync without `replace` needs a stored `server_knowledge`. | Replace only once | Recovery and plan change use the same path; `paychecks.splits` would name deleted accounts. |
| D-7 | Each run sends one `GET /plans/{plan_id}`, with `last_knowledge_of_server` in delta mode. | Per-resource requests | A7; one request per run (S1-C18). |
| D-8 | The run first checks `pg_is_in_recovery()` (standby: 503 or skip), then takes `pg_try_advisory_xact_lock(84211, hashtext(user_id::text))` in its transaction (busy: 409 or skip). | Lock across servers | Observed: the standby backend has its own read-only database, so it never syncs; the lock serializes runs on the primary (A4). |
| D-9 | The transaction stays open during the YNAB request. Order in the transaction: lock, read state, fetch, map, apply, balance check, write state, commit. On failure: roll back, then write the error outcome in a new statement. | Session lock on a separate connection | One transaction saves `server_knowledge` with the data (A8). |
| D-10 | Client timeout 60 s for the whole request; response body limit 128 MiB. | No limits | The server stops at 30 s (S1-C11); a bound keeps memory finite. |
| D-11 | Error texts: `YNAB HTTP <status> (<id> <name>): <text>`; without `(<id> <name>)` when the body does not parse (K2). `<text>`: 401 `token invalid or revoked`; 429, or 403 with id `403.4`: `YNAB limit reached; try later`; 503 `retry later`; 404 `plan not found`; otherwise `detail` from the body, else `request failed`. Timeout `YNAB request timed out after 60 s`; transport `YNAB unreachable: <error without URL>`; body `YNAB response not understood: <serde text>`; size `YNAB response larger than 128 MiB`. All map to 502 through `ApiError::Upstream`. | Pass YNAB status codes through | A10; 502 says the upstream failed (ST-29). |
| D-12 | A transfer pair is one Altitude row of `kind='transfer'`. The kept side is the one with `amount < 0`; with amount 0, the smaller YNAB id. The row is keyed by the kept side; both YNAB ids link to it. A transfer whose kept side is not in the export is mirrored from the other side (account and `transfer_account_id` swapped, amount negated). `envelope_id` comes from the kept side's category, else from the other side's; a deleted side gives none. When not exactly one of two live sides is negative, the side with the smaller YNAB id is kept and the row is still written from the account that the money leaves. A deleted kept side with a live other side gives only the delete. The amount of a deleted side in the export still counts when the kept side is chosen. | Two rows | Q4; every pair gives exactly one record (ST-28); decisions.md A96, A103, A132. |
| D-13 | When one side of a transfer is a subtransaction, the split part carries the transfer and the whole transaction on the other side gives no row (counted in `transfer_counterparts` of the change set and of the report), on either sign, and a delete of its id. | Outflow side always | The split parts must keep their sum (Q5); G4; an earlier row for that id must not count twice (decisions.md A97). |
| D-14 | Split parts in `transaction_splits`; the parent keeps its amount and account. Totals: a row with parts counts its parts by part envelope; a part with `transfer_account_id` is a transfer (not income, not spending) and moves `-amount_cents` on that account. The parent's `envelope_id` comes from its own category (null when that category has no envelope, G6). | Parts as separate transactions | Q5; `budget_account_totals` stays correct. |
| D-15 | Every transaction row in the API has `splits` (`[]` when not split), order `sort_order, id`. POST and PATCH accept `splits`: 2 to 100 parts, sum equal to `amount_cents`, parent `envelope_id` null, parent `transfer_account_id` null, parent `kind` `normal`. Texts: `a split needs 2 to 100 parts`, `split amounts must add up to amount_cents`, `a split transaction cannot have an envelope`, `a split transaction cannot be a transfer`, `a split transaction must be kind normal`; checked in this order, the first that applies is sent. `[]` or `null` means not split, on create and on update. An update of a row that keeps its parts and sets `amount_cents`, `envelope_id`, `transfer_account_id` or `kind` is checked on the resulting row in the same order, so that a row with 1 part left gets the count text whatever the amount; an update that sets none of them is not checked. | Separate splits endpoint | One read gives the month view everything; decisions.md A85 to A87, A111. |
| D-16 | Category groups: table, API, `envelopes.group_id`. A YNAB group with `internal=true` gets no Altitude group; its non-internal categories get `group_id` null. A group id without a link also gives `group_id` null, for example when a delta holds the category and not its internal group. `hidden` or `deleted` maps to `archived=true`. | Group name column on envelopes | Q6; sort and archive per group. |
| D-17 | A card payment category becomes `kind='payment'` with `linked_account_id` of its card account; every other category is `kind='normal'`. Group name = the group in the export, else `category_group_name` (S3-I150), else unknown. Other name than `Credit Card Payments`: normal. `Credit Card Payments`: the account already linked (`Known.payment_categories`), else a `creditCard` or `lineOfCredit` account of the category's name in the export, open before closed or deleted, then export order, else normal. Unknown: a category in `Known.payment_categories` keeps kind and account, else normal. A linked account that the export shows with another type does not count. This rule comes before the internal rule; group and archived flag follow D-16. M08 builds the narrower rule of R-046 and R-047; M19 and M21 replace it. | No payment mapping | Q6; G1: the name is the only signal at first; a delta can leave out the group and the account; decisions.md A91 to A93. |
| D-18 | `sort_order`: in replace mode the index in the export array; in delta mode a new row gets (maximum of the user's table before the run, -1 when it has no rows) + 1 + its index in that area's full record list, updates included, so gaps are allowed; an existing row keeps its value. | Sort by name | Q6 "sort order follows YNAB"; G2. |
| D-19 | YNAB overwrites only mapped fields: accounts `name, kind, on_budget, archived`; groups `name, archived`; envelopes `name, group_id, kind, linked_account_id, archived`; transactions `account_id, date, amount_cents, payee, note, envelope_id, transfer_account_id, kind, cleared`; parts all fields. `icon`, `limit_cents`, `import_hash` and delta `sort_order` stay. A linked row deleted in Altitude is created again at the next YNAB change of that entity. Known limit: a split row deleted or divided again in Altitude and then changed in YNAB can lack the parts that YNAB does not send; `split_sum_mismatches` counts it and a replace repairs it. | Lock synced rows | Q2: YNAB is the source of truth for rows it created; decisions.md A99, A118. |
| D-20 | Allocations: `budgeted != 0` upserts `(month, envelope)`; `budgeted == 0`, a deleted month category or a deleted month deletes it. Only envelopes linked to YNAB categories are touched; unlinked categories are counted in `months.skipped`. | Store zeros | An allocation means an assigned amount; zero falls back to the average. |
| D-21 | Bar reference: `limit_cents`, else the month allocation, else `baselineFor`. Labels `limit $x`, `assigned $x`, `avg $x`. The help text of `EnvelopeManager` states this order. | Allocation before limit | The limit is the user's explicit setting and drives the over-limit warning. |
| D-22 | Scheduler: `YNAB_SYNC_INTERVAL_MINUTES` (default 30, `0` off, valid `5..1440`); first tick one interval after start; a tick skips on standby, missing user, no first sync or busy; a failed run is stored and logged at `warn`; the next tick tries again. | Cron expression | A4; at most 2 requests per hour by default. |
| D-23 | `/api/sync/ynab` answers 404 `not found` when the sync is off, the sync user does not exist, or the caller is another user; the frontend shows `Sync` only after a 200 from `GET`. | 403 | The feature is invisible to other users (A1). |
| D-24 | Offline mode: `localBudgetStore.js` stores groups and parts (parts inline as `splits` on the transaction object) with the same validation texts; `listAllocations` returns `[]`; no sync. It does not check that a `group_id` exists; an update of an unknown group gives `Category group not found.`; an envelope saved earlier has no key `group_id` and counts as one without a group. | Read-only splits offline | A21; the stores stay call-for-call mirrors (ST-37); the form offers only existing groups (decisions.md A128). |
| D-25 | The deploy files pass the `YNAB_*` variables only in the last chain (`sync-api`), so the sync stays off in deployments until every area and the CSV import of split parts (`split-form`) have landed. | Wire deploy first | Intermediate landings must not write partial data or a wrong starting balance; decisions.md A170. |
| D-26 | A transaction whose payee name equals `Starting Balance` exactly becomes `kind='starting'` with `envelope_id` null. | Prefix match | A14. |
| D-27 | Parts from YNAB are stored as given. After the apply, `split_sum_mismatches` counts in the database the linked rows with parts whose sum differs from the amount. API writes require an equal sum (D-15). | Refuse the sync; count in the mapping | G3, G7; a delta with some of the parts would give false counts; decisions.md A99. |
| D-28 | The balance check compares only accounts present in the export and not deleted; the difference list is sorted by account name, then id. | Compare all linked accounts | G5. |
| D-29 | The envelope list groups rows under category groups ordered by `sort_order, created_at`; rows with no group, and `Unassigned`, go under `Other` last; inside a group, rows keep the existing order (spent, descending); a group heading shows only when it has rows, also for an archived group; groups equal in both keys keep the server order. | Group by name | Q6, A9; decisions.md A105. |
| D-30 | Currency: `decimal_digits > 2` refuses the run with `YNAB plan currency <iso_code> uses <n> decimal digits; Altitude supports at most 2`; a null or absent `currency_format` refuses a replace run with `YNAB plan currency format is unknown` and is ignored in a delta run. | Convert other currencies | A11; S3-R22 allows null. |
| D-31 | `months[].month` must match `YYYY-MM-01`; otherwise the run fails with `YNAB month not understood: <value>`. | Skip the month | A12; a silent skip loses rows (ST-28). |
| D-32 | A deleted payee leaves `ynab_payees`; a payee whose cached name differed before the run updates `payee` on every transaction and part whose link has that `payee_ynab_id`. A payee without a cache row renames nothing. | Stale payee text | D-3; decisions.md A164. |
| D-33 | A transaction whose account has no link, or a part whose parent has no link, no row or a row of kind other than `normal`, is skipped and counted (`transactions.skipped`, `transactions.splits_skipped`). A category id with no envelope link gives `envelope_id` null. | Fail the run | ST-28; internal categories have no envelope by design (A16). |
| D-34 | Tests use a generic fake YNAB server (`backend/tests/fake_ynab/mod.rs`, Axum on `127.0.0.1:0`) that records each request (method, path, query, headers). `FakeYnab::start(status, body)` gives one answer to every request; `FakeYnab::start_answers(Vec<(String, u16, String)>)` (S11) serves listed `(path and query, status, body)` answers, and a request that is not listed gets 404 with an empty body and is recorded. | Mock trait in the client | No trait with one caller (ST-17); real HTTP is tested. |
| D-35 | Account types: `checking`, `savings`, `cash` keep their name; `creditCard`, `lineOfCredit`, `otherLiability`, `mortgage`, `autoLoan`, `studentLoan`, `personalLoan`, `medicalDebt`, `otherDebt` map to `credit`; `otherAsset` to `savings`; any other value to `checking`, listed once in `accounts.unknown_types` (sorted). `closed` or `deleted` maps to `archived=true`. | Enum in the wire type | A13; an unknown type must not fail the parse (S3-I136 can grow). |
| D-36 | Transaction fields: `memo` to `note`; `cleared` `cleared` or `reconciled` to `true`, any other value to `false`; `approved`, flags, `import_id`, `matched_transaction_id` and `debt_transaction_type` are not stored. | Store flags | A15. |
| D-37 | `check_currency`, `map_accounts` and `map_categories` take `mode: SyncMode`; step M10 changes the `full: bool` signatures committed in M01 and M02. | Keep `full: bool` | ST-15; decisions.md A37. |
| D-38 | Wire types: S3 property names, `r#type` for `type`, S3 required and nullable flags, `#[serde(default)]` on the `PlanDetail` arrays and on `Month.categories`; `ErrorResponse { error: ErrorDetail }` parses a non-2xx body. Fields with no reader stay unmodelled or parsed and unused. | Names chosen per step | decisions.md A29 to A32; testers and implementers use one set of names. |
| D-39 | `Month` keeps a private `String`; `Month::as_str` (M09) is the only reader outside `model.rs`. `LinkKind`, `AccountKind`, `EnvelopeKind` and `TxKind` give their database value through `as_str`. | Public field; string literals in `apply*.rs` | ST-15; decisions.md A35, A39. |
| D-40 | Mapping record and `*Changes` field names are those under Interfaces; sort hints are `Option<i32>` to match the `int` column `sort_order`. | Names chosen per step | decisions.md A36; G2. |
| D-41 | Unit tests stay in the product files (`wire.rs`, `model.rs`, `money.rs`, `map*.rs`) under `#[cfg(test)]`. Only fixtures and files under `backend/tests/` are locked; the chain review checks that tester-written test functions in product files are unchanged by the implementer. | Unit tests in `backend/tests/` | Private items (`Month.0`, helpers) are testable only from inside the module; decisions.md A41. |
| D-42 | A value that the database refuses gives 400 `invalid value` on every route; the database message goes to the server log at `warn`. | Keep the database text | ST-31; decisions.md Addendum 2026-12-25, Q1. |
| D-43 | Every bad body of `POST /api/sync/ynab` gives 400: no body, wrong content type, invalid JSON, too large, wrong JSON. A JSON object that is not `{}` or `{"replace": <bool>}` gets `body must be {} or {"replace": true or false}`; the other texts are not part of the contract. For a repeated key the last value wins. A hidden caller gets 404 before the body is read. | 413, 415, 422 per cause | One status for one client mistake; decisions.md A60, A61. |
| D-44 | Refused runs (`FirstSyncRequired`, `PlanChanged`, `Busy`, `Standby`) store nothing and keep the last outcome; failed runs (`Ynab`, `Map`, `Plan`, `Db`, `Internal`) store their text. `last_error` holds the full database text; `GET` shows `database error`; a failed `POST` answers 500 `internal error`. `routes/sync.rs` recognises the text by its prefix `database error: `. | Store refusals | decisions.md A52, A59; `sync_api.rs` fails when the two prefixes differ. |
| D-45 | A panic inside a run is caught in `run_sync` (`futures_util` `catch_unwind`) and becomes `SyncError::Internal`; the panic text is not stored and not sent. A run cut off by a server stop or crash stores no outcome. Known limits: the default panic hook writes the panic text to the server log; a new run can get `Busy` for a moment, until the rollback has ended; a panic in the log line after the commit would store `error` for a run whose data and knowledge are stored. | Let the panic end the task | The scheduler loop must go on; decisions.md A53, A54, A137 to A139. |
| D-46 | `archived` counters count every applied record with `archived=true`, new or updated. | Count only changes to archived | Landed in S02; decisions.md A46. |
| D-47 | Stored reports are read with `#[serde(default)]` on the stats structs. | Clear `last_report` on upgrade | A new counter must not make `GET /api/sync/ynab` fail; decisions.md A47. |
| D-48 | Run instants are cut to whole microseconds when they are taken. | Tolerance in tests | `timestamptz` holds microseconds; stored times and logged `duration_ms` agree; decisions.md A55. |
| D-49 | After the first sync `SyncPanel` shows a `Replace everything` section below `Sync now`, with the same tick box and `Replace and sync` button as the first sync. | API only | A changed `YNAB_PLAN_ID` needs a replace (D-5); decisions.md Addendum 2026-12-25, Q3. |
| D-50 | `SyncPanel` allows one run at a time: its controls are disabled from the click until the status read after the run has ended. The click clears the tick. A successful run calls `onSynced(report)`, also when the panel is closed by then; `BudgetView` then reloads the month on show and clears the envelope filter. An answer for a month that is no longer on show changes nothing on screen. | Keep the tick for a retry | A replace deletes all budget data, so each one needs its own tick; decisions.md A72 to A75, A79. |
| D-51 | `SyncStatus` gets no `running` field and the panel does not poll; a run of another client or of the scheduler is seen as 409 `a sync is already running` and handled as a failed run. | `running` field with polling | The server lock already prevents two runs (D-8); decisions.md A77. |
| D-52 | The panel shows `Loading…` while the status loads, `YNAB sync is not available.` for `null`, and the error text with `Try again` for a failed read; none of the three shows a sync control. | Keep the last status after a failed read | An old status can offer the wrong controls; decisions.md A78. |
| D-53 | After the first sync `SyncPanel` shows the plan name, one last-run line with `fmtDeadline(finished_at)`, and the report lines of R-176 in that order. A null value or an absent counter gets no line; 0 is shown. | Show every `SyncReport` field; show 0 for an absent counter | `splits_deleted` is shown because a sync can delete parts that the user entered; the other counters are normal effects of the mapping; a 0 would say that an area was synced; decisions.md A81 to A84, A160, A161. |
| D-54 | Transactions apply in this order: payees, transaction deletes, transaction upserts, split deletes, deletes of parts without a link (D-64), split upserts, payee renames. After an upsert only the record's own one or two YNAB ids link to the row; when the other id had its own row, that row is deleted. Deleting a row also deletes its links and the links of its parts. `transactions.deleted` and `splits_deleted` count only rows that existed. A change set with the delete of `b` and a transfer record `a` that names `b` deletes the row and inserts it again on each apply. | Export order | A delete of one side of a pair must not remove the row of the live side; decisions.md A95, A172. |
| D-55 | `Known.payment_categories` (YNAB category id to YNAB account id, read from linked payment envelopes) replaces `Known.credit_accounts`. The chain `card-payments` also changes `wire.rs`, `apply.rs` and `backend/tests/ynab_apply.rs`, because `Known` and `Category` are compiled into them. | Account names | A name can change, and `credit` also holds loans; decisions.md A92. |
| D-56 | An existing part keeps its `sort_order`, also when its record names another parent and the part moves there; a new part gets the maximum of its parent's parts (-1 with none) + 1, in export order. `SplitRecord.sort_hint` is not read. | Sort by the hint | G7: in a delta with one part the hint is 0; decisions.md A98, A162. |
| D-57 | A transfer record tells which side is alone in the export (`only_side`). On an existing row: the category of a lone on-budget side counts, also none; a lone tracking side leaves `envelope_id`; a lone side that is not kept leaves `payee`, `note` and `cleared`. A new row takes all values from the record. The apply step reads `on_budget` of the side's account from the database. Known limit: a lone kept side with an amount above 0, whose counterpart is in the export as deleted with an amount of 0 or more, gives a record written from the other account, so the step reads the flag of the wrong account. Example: `a` `50000` on X (on budget), deleted `b` `50000` or `0` on Y (tracking), row linked only to `a`: the row keeps its envelope and does not take the category of `a`. Account, amount and date are right. The user sees the old envelope on that row; no report line shows it; the next change of `a` or a replace corrects it (decisions.md A156). | `on_budget` in `Known` | The accounts are applied before the transactions, so the database has the current flag; decisions.md A96. |
| D-58 | Split parts are stored only under rows of kind `normal`. A transfer or starting row stays one plain row; its YNAB parts are counted in `splits_skipped`. A row that changes to another kind loses its parts and their links. Known limit: the mapping knows only stored parts. After a split YNAB starting balance with a transfer part, a later delta with only the other side of that part adds a transfer row, and its amount counts twice on the account of the split. The user notices it in `SyncPanel`: `Split parts skipped` is above 0 after the run that skips the parts, and a line `Balance of <name>` appears after a run whose export holds the affected account (decisions.md A158). | Parts under a transfer | decisions.md Addendum third gap revision, Q1; D-15 has the same rule for the API. |
| D-59 | T1 proves the client timeout with a 100 to 500 ms timeout against a local listener that never completes its answer. | T3 only | CI does not run T3 before a landing; decisions.md A100. |
| D-60 | `sandbox/run.sh` waits up to 30 s for a running container and never removes it; only `--fresh` does. A stopped container is replaced; a lost race on the container name leads to waiting; a Docker error ends the script. Known limits: a paused container ends the script with the Docker text and exit 1; while another process still removes the container, the script can end with exit 1 after 30 s and the next start works (decisions.md A127). `sandbox/run-test.sh` tests it with a stub `docker`, and `sandbox/test-db.sh` runs that test first, so T0 and T1 have it. | Retry count before the removal | The container is shared by all worktrees; decisions.md A101. |
| D-61 | `Heatmap` uses CSS classes for its cells, `React.memo` and one date formatter for the module, so the tooltips use the time zone of the page load until a reload (decisions.md A129). Observed 2026-12-25 on a copy with load average about 5: `App.test.jsx` 10.7 s before, 8.7 s after (mean of 2 runs). The 5000 ms limit stays. | Raise the test limit | decisions.md A102. |
| D-62 | A failed reload after a sync is shown by `BudgetView` in a toast; `onSynced` never throws. A successful reload of the month on show, by `Try again` or after a sync, clears the error screen; a failed one leaves it. | Handle it in `SyncPanel` | The panel does not know the budget reads; decisions.md A106. |
| D-63 | The rows of one account through a date, on the server and in the local store, include each split row with a part whose `transfer_account_id` is that account, once and with all its parts. `balanceDelta` adds `-amount_cents` of these parts. `accountBalances` stays, because no caller gives it rows with parts. | A new endpoint for account balances at a date | The result equals `budget_account_totals` (D-14), so a CSV import sets the right starting balance; decisions.md A110. |
| D-64 | When a run applies split records to a row, it first deletes the parts of that row that have no YNAB link and counts them in `splits_deleted`. Split deletes alone, or a changed row without parts, leave the parts that the user made. | Keep both sets of parts | Altitude gives each part a new id on every edit (D-65), so the parts of YNAB would count twice; decisions.md A118. |
| D-65 | The API gives each part a new id, sets `sort_order` to its position from 0 and returns the parts in input order. It ignores `id` and `sort_order` from the caller. An absent `envelope_id`, `transfer_account_id`, `payee` or `note` of a part is null. | Keep the ids that the caller sends | The same rule as the local store; decisions.md A112. |
| D-66 | `TransactionForm` offers the split only for kind `normal`. `Split` starts with two empty parts and hides the envelope choice; when the last part is removed the choice returns with its earlier value. The form negates all parts, transfer parts included, when the sign that the editor sees changes. A change of the amount leaves the parts. A change to `Transfer` hides the editor and keeps the parts in the form until it is saved. | Scale the parts with the amount; negate in `SplitEditor` | The figures on screen stay the same; decisions.md A113 to A116. |
| D-67 | `TransactionForm` sends `splits` only when the parts changed: `[]` for a split row that is no longer split, no key when the parts are as they were when the form opened. | Send `splits` on every save | A change of the note keeps the part ids and so their YNAB links; decisions.md A119. |
| D-68 | For a split row, the over-limit toast and the envelope filter read the parts and not the `envelope_id` of the row. The toast uses the parts of the row that the store returns. | Read the parent envelope | A sync can set a category on a row that the user divided; decisions.md A121. |
| D-69 | The test helper tries a lost connection again, up to 5 more times with a pause of 100 ms, at the first connect, at the start of the pool and in `drop_db`. Lost is: `sqlx::Error::Protocol` with a text that starts with `unexpected response from SSLRequest: 0x00`, or `sqlx::Error::Io` of kind `UnexpectedEof`, `ConnectionReset`, `ConnectionAborted` or `BrokenPipe`. Only the connect is repeated, never a statement. The later connections of the pool: D-71. | `sslmode=disable` for the test database | sqlx 0.8.6 reads a closed connection as `0x00`, so another mode only moves the error; it adds its source location to the text; decisions.md A120, A131. |
| D-70 | `fieldStyle` and `smallBtn` move to `formStyles.js`; `SplitEditor.jsx` imports them from there and `BudgetForms.jsx` exports them again. | Import `BudgetForms.jsx` in `SplitEditor.jsx` | `BudgetForms.jsx` imports `SplitEditor.jsx`, so the import would be circular. |
| D-71 | A test pool, also the second pool of a standby test, has 4 connections, and `full_pool` opens all of them at the start, each with the retry of D-69; a full pool waits for a free connection and opens no new one. The sandbox allows 300 connections. Not covered: a connection that breaks after it was opened and the one that replaces it, and a loss in the middle of a statement. A test that needs more than 4 connections at once fails with `PoolTimedOut`. | A retry around `migrate` | It does not cover the statements after `migrate`; sqlx returns a connection in a spawned task, so the pool opens a second one early; 3 checks at once could reach 100 connections; decisions.md A134, A135, A174. |
| D-72 | The link of a split part stays when its row or part is deleted or replaced outside the sync. Only the sync removes it: with a split delete, with the row (D-54, D-58) or in a replace. `load_known` returns the ids of all part links, whether the part exists or not. | Delete the links of parts that are gone | The link says that the YNAB id is a split part. Without it, a delta with only the other side of the part adds a second row, and the money counts twice; decisions.md A153. |
| D-73 | `scheduler_period` in `config.rs` gives the period or `None`; the private `start_scheduler` in `main.rs` spawns `run_every` with it, and `serve` calls it once. | A yes/no function and a spawn inside `serve` | No test starts `serve` with a database; a private function without a caller fails Clippy, and the unit test proves the unit of the period; decisions.md A167. |

## Testing

| Component | Level | Tests | Full check runs |
| --- | --- | --- | --- |
| D | SQL schema tests in one rolled-back transaction | `database/tests/*.sql` | `sandbox/test-db.sh` |
| Y | Unit (`wire.rs` against fixture JSON, tests inside `wire.rs`, D-41); integration against the fake server; timeout against a silent local listener at T1 (D-59) | `cargo test --lib ynab::wire`, `cargo test --test ynab_client`, `--test ynab_client_errors`, `--test ynab_client_plans` | `cargo test --locked` |
| M | Unit, table-driven, no I/O, tests inside each module (D-41) | `cargo test --lib ynab::` | `cargo test --locked` |
| S | Integration against a new sandbox database per test; sync runs against the fake server; scheduler `tick` without wall clock; scheduler loop and the 10 000-transaction run are `#[ignore]` (T3) | `cargo test --test ynab_apply*`, `--test ynab_sync*`, `--test ynab_scheduler` | `cargo test --locked`; T3: `cargo test --release -- --ignored` |
| R | API tests through `common::spawn_with` and the fake server; end-to-end replace then delta with full fixtures | `cargo test --test sync_api`, `--test sync_e2e`, `--test error_text` | `cargo test --locked`, `deploy/smoke-test.sh` (sync off) |
| B | API tests through `common::spawn` | `cargo test --test budget_groups`, `budget_allocations`, `budget_splits` | `cargo test --locked` |
| F | Vitest unit tests for pure modules and stores (`api.js` `request` mocked with `vi.mock`); Testing Library component tests | `npx vitest run <file>` | `npm test`, `npm run build` |
| T | Script test with a stub `docker` and a stub `sleep`, no container; test of the connection helper through a local proxy to the sandbox database that closes chosen connections (D-69, D-71) | `sandbox/run-test.sh`; `cargo test --test common_connect` | `sandbox/test-db.sh`; `cargo test --locked` |
| Z | Architecture tests and lint configuration | `cargo test --test arch`, `npx vitest run src/lib/budget/arch.test.js` | `CHECK_T1` |
