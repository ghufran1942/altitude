# ynab-sync: decisions

Goal: Pull accounts, categories, transactions and monthly budgets from YNAB into Altitude.

Base branch: `budget-v2` (`DEFAULT_BRANCH` in `.devteam/config`).

Answers were given by the user on 2026-12-23. Item IDs refer to `docs/reference/digest/`.

## Questions and answers

### Q1. Token and where the sync runs

Answer: **The backend syncs with one Personal Access Token from a server environment variable, for one configured Altitude user.**

- The token comes from a new environment variable (`YNAB_TOKEN`). It is not stored in the database, and there is no token UI.
- Only one Altitude user can sync. A second environment variable names that user (assumption A1).
- This is a correct use of a PAT, because the token owner runs the server (S1-X01, S1-X02, S1-R49).
- `reqwest` moves from dev-dependencies to dependencies.

### Q2. One-time import or repeatable sync

Answer: **A repeatable sync. The user can start it with a manual "Sync now", and the backend also runs it on a schedule.**

- The sync is incremental. It sends `last_knowledge_of_server` and stores the returned `server_knowledge` (S1-I38, S1-R16).
- YNAB is the source of truth for every row it created. A YNAB change overwrites the linked Altitude row, and a YNAB deletion deletes it. Rows created only in Altitude are never changed.
- The scheduled sync must run on one instance only. Deploy has a primary and a standby (`deploy/ha-test.sh`). Each run counts against 200 requests per hour per token (S1-C18).

### Q3. First sync when Altitude already has data

Answer: **Replace.** The first sync deletes the user's accounts, envelopes, transactions and allocations, then imports from YNAB.

- This loses data, so it needs an explicit confirmation step. A scheduled run must never do the first sync (assumption A3).

### Q4. Transfers

Answer: **One Altitude row for each YNAB transfer pair.** The row goes on the outflow side with the negative amount, `kind='transfer'`, and `transfer_account_id` set to the receiving account.

- `budget_account_totals` and `balanceDelta` stay correct with no schema change.
- A YNAB transfer to a tracking account that carries a category keeps its `envelope_id`. It does not count as spending, because `budget_monthly_totals` counts only `kind='normal'`.

### Q5. Split transactions

Answer: **Add split support to the schema, the API and the UI.**

- A YNAB transaction with subtransactions (S2-D8, S2-I55) is stored as one split transaction in Altitude.
- Envelope totals and balances must count each split part against its own envelope.
- A subtransaction with `transfer_account_id` follows Q4.
- This adds a migration and a frontend chain. CSV import and manual entry must keep working on transactions that are not split.

### Q6. Categories and category groups

Answer: **Add category groups:** a new table, an API, and a BudgetView grouped by category group, plus the credit card payment mapping.

- Each YNAB category group becomes an Altitude category group. Each YNAB category becomes an envelope in its group. Sort order follows YNAB.
- A credit card payment category becomes a `kind='payment'` envelope linked to its card account through `linked_account_id`.
- Existing envelopes that have no group must still work (assumption A9).

### Q7. Monthly budgets

Answer: **Write the budgeted amounts to `allocations`, add an API, and show them in the UI.**

- The source is the per-month category `budgeted` amount from `months[].categories[]` in the plan export (S2-I12, S2-D6). It is stored in `allocations` (month `YYYY-MM`, envelope, cents).
- Add `GET /api/allocations?month=YYYY-MM`.
- BudgetView uses the allocation as the reference for each envelope bar when one exists. Otherwise it keeps the 3-month `baselineFor` average.

### Q8. Transaction fields missing from the digest (K13)

Answer: **A human adds the YNAB OpenAPI specification (or a full plan-export response) to `docs/reference/`, and the digest is rebuilt before stage 4.**

- Requirements cite an item ID for every YNAB field they use.
- Stage 2 (standards) and stage 3 (architecture) can go on before then. Stage 4 (requirements) waits for the new digest.
- The user added the spec as `docs/reference/api-1.json` (OpenAPI 3.1.1, YNAB API 1.95.0). It is digested as S3.

## Assumptions

The architect proposed these, adjusted to the answers above. Each one stands unless a human changes it.

- A1. Sync user: a second environment variable names the one Altitude user who syncs (for example `YNAB_USER_EMAIL`). If either variable is missing, the YNAB routes and the scheduler are off. The routes then answer 404 or "not configured". The token is never logged and never returned by the API.
- A2. Scope is pull only, from YNAB to Altitude. No YNAB write endpoint is used. The transactions-write card, K12 and K15 are out of scope.
- A3. Replace confirmation: the first sync runs only from a user action that confirms the deletion. The scheduler runs only after a first sync has finished and `server_knowledge` is stored.
- A4. Scheduler: one interval (default 30 minutes; set by environment variable). A PostgreSQL advisory lock allows one sync per user at a time, across the primary and the standby. A manual sync and a scheduled sync never run at once.
- A5. Plan selection: the plan id comes from an environment variable or is chosen once from `GET /plans` (S2-I7). The design picks one, and it is recorded as a D-n. `default` and `last-used` (S2-R28) are not used.
- A6. Paths: only `/plans/{plan_id}` (S1-I73). This settles K6 and K7: "budget" and "plan" are one concept.
- A7. Fetch: each sync makes one `GET /plans/{plan_id}` full export (S2-I11), with `last_knowledge_of_server` after the first sync (S2-I14). One request returns accounts, category groups, categories, months and transactions. It has no `since_date` default of one year (S1-C22, K11). K9, K10 and K11 do not apply.
- A8. Atomic apply: one sync is one database transaction. The sync saves `server_knowledge` only after that transaction commits.
- A9. Envelopes without a group: rows created before this goal, or by hand, have no group. The UI shows them under a default heading.
- A10. Errors: any response other than 2xx stops the sync. The report gives the HTTP status, plus `error.id` and `error.name` when the body parses as JSON (K2). 429 and 403.4 both report "YNAB limit reached; try later", with no automatic retry (S1-X15, K4). 401 reports "token invalid or revoked" (S1-I23). 503 reports "retry later" (S1-C11). The scheduler logs the error and tries at its next interval.
- A11. Amounts: Altitude uses USD cents only. cents = milliunits / 10 (S1-F02, S1-C12, S1-C13). YNAB and Altitude use the same sign: negative is an outflow. The sync refuses a plan with `currency_format.decimal_digits` > 2 and names the `iso_code` in the error (S2-I9). A milliunit value that is not a multiple of 10 is rounded half away from zero, and the sync reports how many it rounded. This settles K8 for this goal.
- A12. Dates: YNAB `date` (S1-I36, S1-C17) is stored unchanged in `transactions.date`. YNAB month `YYYY-MM-01` becomes allocation month `YYYY-MM`.
- A13. Accounts: `name` maps to `name`. The `type` values checking, savings and cash map to the same `kind`. creditCard, lineOfCredit, otherLiability and every loan type map to `credit`. otherAsset maps to `savings`. An unknown type maps to `checking`, and the sync reports it. `on_budget` maps to `on_budget`, and `closed` maps to `archived` (S2-I18). `accounts.kind` does not change.
- A14. Starting balance: a YNAB transaction with the payee "Starting Balance" (S1-X24, S2-X8) becomes `kind='starting'`.
- A15. Transaction fields: `payee_name` maps to `payee` and `memo` to `note`. `cleared` "cleared" or "reconciled" maps to `cleared=true`, and "uncleared" to `cleared=false`. Flags are dropped. Unapproved transactions are included. YNAB leaves out pending transactions (S2-R16).
- A16. Internal categories: a category with `internal=true` (S1-I68), such as "Ready to Assign", gets no envelope. Its transactions have `envelope_id` null, so `isIncome` counts a positive amount as income. A hidden category becomes an envelope with `archived=true`.
- A17. Monthly budgets: the sync imports only `budgeted`. It does not store `activity`, `balance`, `to_be_budgeted` or `age_of_money`.
- A18. ID links: a new table keyed by (user_id, YNAB entity kind, YNAB id) links YNAB ids to Altitude rows. Altitude rows keep their own ids. Stage 3 picks the exact form and records it as a D-n.
- A19. Deletions: a delta entity with `deleted=true` deletes the linked Altitude transaction, split part or allocation. A deleted account, category or category group archives the linked row instead.
- A20. Balance check: after each sync, the sync compares each synced account's Altitude balance (`budget_account_totals`) with the YNAB `balance` / 10. It reports any difference and does not raise an error.
- A21. Offline mode (`localBudgetStore.js`): YNAB sync is not available. Split transactions and category groups must still work there, or be read-only. Stage 3 decides.
- A22. Terms: the UI shows the S1-R25 disclaimer where the sync is offered. No Altitude name contains "YNAB" (S1-X22). No data goes to third parties (S1-X16).
- A23. Tests: T1 has no network access. Tests run the YNAB client against a local fake HTTP server in `backend/tests/`, and no test calls api.ynab.com.
- A24. Out of scope: payees as entities, payee locations, scheduled transactions, money movements (K14), category goals (K1, K16), OAuth (K3), changelog ordering (K5).

## Conflicts disposition

| K | Disposition |
| --- | --- |
| K1 | n/a (goals out of scope) |
| K2 | A10 (lenient error parse) |
| K3 | n/a (no OAuth) |
| K4 | A10 |
| K5 | n/a |
| K6, K7 | A6 |
| K8 | A11 |
| K9, K10, K11 | n/a (A7) |
| K12 | n/a (pull only) |
| K13 | Q8: settled by S3 (`api-1.json`) |
| K14, K15, K16 | n/a |

## Addendum 2026-12-23: CI coverage of budget-v2

Question: GitHub runs scheduled workflows from the copy of `ci.yml` on the repository default branch `main` (v1 code), so `ref: budget-v2` on the scheduled `t3` never takes effect, and pushes to `budget-v2` start no CI. How does CI cover `budget-v2`?

Answer: **Push trigger, manual t3.**

- `budget-v2` is in `on.push.branches`; jobs `t1` and `t2` run on each push to `budget-v2`.
- Job `t2` and job `steps` use `budget-v2` as their base branch.
- Job `t3` runs `cargo test --release --locked -- --ignored` in `backend/` when dispatched manually (`workflow_dispatch`) from `budget-v2`; it checks out the dispatched ref.
- The nightly `schedule` stays on `main`, unchanged.
- Recorded in `guardrails.md` G-24, G-25 and `plan.md` Z07.

## Addendum 2026-12-23: cargo audit allow-list

Question: CI job `t2` fails at `cargo audit` in `backend/` on RUSTSEC-2026-0459 (libsqlite3-sys 0.30.1) and RUSTSEC-2023-0071 (rsa 0.9.10, Marvin timing attack). Both crates are in `backend/Cargo.lock` only as the optional sqlx 0.8 drivers `sqlx-sqlite` and `sqlx-mysql`. `backend/Cargo.toml` enables sqlx with `default-features = false` and only the `postgres` driver; `cargo tree --target all -e all -i <crate>` prints nothing for either crate. `budget-v2` had both advisories before this design. How does CI pass?

Answer: **Ignore list, with reasons.**

- `backend/.cargo/audit.toml` lists the two IDs under `[advisories] ignore`. `cargo audit` reads it from `backend/`, so CI jobs `t2` and `t3` do not change.
- Each ID has a comment: the crate is in the lock file only and is not compiled.
- An entry is removed when `backend/Cargo.lock` no longer holds the driver that pulls the crate in.
- No dependency is upgraded. The chrono "unmaintained" warning (RUSTSEC-2026-0543) does not fail the job and is not listed.
- Recorded in `guardrails.md` G-26 and `plan.md` Z08.

## Addendum 2026-12-24: gap revision

Goal: close the requirement gaps in `.devteam/state/gaps/ynab-sync.md` (35 lines from the skeleton and guardrails chains).

**Q1.** `budget-v2` is not on `origin`. CI job t2 (G-22, Z06) diffs `origin/budget-v2...HEAD`, job `steps` (G-15) uses `budget-v2` as its base, and the Z07 push trigger (G-24) never fires. How does CI get `origin/budget-v2`?

**Answer:** A human pushes `budget-v2` to `origin` before the next integration CI run. Done on 2026-12-24 (`b13febd`). G-15, G-22, G-24 and G-25 stay as designed.

**Assumptions**

- A25. No unresolved entry in `conflicts.md` affects this revision. K18 and K20 are already disposed in architecture.md.
- A26. Z04: the first CI t2 run on `integration/ynab-sync` checks `backend/deny.toml`. No design change.
- A27. The Z05 gap (COVERAGE_FLOOR 0) and the Z07 gap (no `budget-v2` push trigger) are stale: commits `bfceff5` and `85d6a0a` close them.
- A28. The Y01 gaps are stale: Y05-Y07 replace Y01. The current `wire.rs` has `budgeted: i64`, required `internal: bool`, and no `date_from_text`.
- A29. Wire field names are the S3 property names, with `r#type` for the JSON key `type`. architecture.md Interfaces lists the fields of every wire type as committed in Y05-Y07.
- A30. Wire fields follow the S3 required and nullable flags (ST-07). `#[serde(default)]` is on the PlanDetail arrays (K18) and on `Month.categories`: an absent array in a delta month is empty.
- A31. `Payee.categorization` and `Payee.default_category_id` stay unmodelled, because no requirement reads them. `Account.cleared_balance` stays parsed and unused.
- A32. architecture.md adds `ErrorResponse { error: ErrorDetail }` to wire.rs, created in Y03. It parses a non-2xx body leniently (D-11, K2).
- A33. R-019: the wire tests prove a serde error. Y02 proves the mapping to `YnabError::Parse` with the prefix `YNAB response not understood: `. The serde text after the prefix is not part of the contract.
- A34. `Month.month` is `NaiveDate`. `map_months` passes the `YYYY-MM-DD` text to `Month::from_ynab`, which refuses a day other than `01` (R-036) and a month `00` or `13` (new edge-case row).
- A35. Interfaces states the committed forms: `Month::from_ynab(&str) -> Result<Month, MapError>` with a private field, and `pub fn as_str(&self) -> &str` added in M09; `LinkKind::as_str()` returns the `ynab_links.kind` check values, tested in S01; `MapError` derives `Debug, Clone, PartialEq` with `thiserror` Display texts from R-034 to R-036, and `<n>` is plain decimal.
- A36. The record and `*Changes` field names are as committed in M02, with `sort_hint: Option<i32>` to match the `int` column `sort_order`.
- A37. ST-15 wins over the `full: bool` signature: `check_currency`, `map_accounts` and `map_categories` take `mode: SyncMode`. A new M step changes `money.rs`, `map_accounts.rs` and `map.rs` before M07.
- A38. D-30 wins over R-063: `map_plan` checks `decimal_digits` in both modes and accepts a null format in delta mode only. R-063 is reworded to match D-30.
- A39. `AccountKind::as_str()` returns `checking`, `savings`, `cash` or `credit`. It is added in the same M step as A37, and S02 uses it.
- A40. R-041 for groups and categories, and R-062 for categories, months and transactions, are already covered by M07, M03 and M09.
- A41. Unit tests stay inside the product files (`wire.rs`, `model.rs`, `map*.rs`), as the architecture Testing table says. Only fixtures and `backend/tests/` files are locked. The chain review checks that the implementer did not change tester-written test functions.
- A42. G-06 stays as written: it matches `_currency` and `_formatted` anywhere in `wire.rs`. Test names and comments avoid those substrings.

## Addendum 2026-12-25: second gap revision

Goal: close the requirement gaps in `.devteam/state/gaps/ynab-sync.md` (58 lines from the skeleton chain). The chains guardrails and skeleton have landed; no landed step changes.

**Q1.** Older routes (accounts, envelopes, transactions, paycheck) answer a broken database rule with the database's own message, against ST-31. Should they hide it?

**Answer:** Hide it. The client gets `invalid value` only; the full message goes to the server log. New step R06 in a new chain: `backend/src/error.rs`, `backend/tests/error_text.rs`.

**Q2.** A replace sync gives every account a new id, so the saved paycheck division points at accounts that no longer exist. What happens to it?

**Answer:** Clear the division, keep the payee and pay days, and say so in the tick box. New label: `Delete all accounts, envelopes, category groups, transactions and allocations in Altitude, clear the paycheck account split, then import from YNAB`.

**Q3.** After the first sync the panel offers only `Sync now` (R-138), but a changed `YNAB_PLAN_ID` needs a full replace. Should the panel offer it again?

**Answer:** Yes. A `Replace everything` section below `Sync now`, with the same tick box as the first sync. New step F15 in `sync-panel`: `SyncPanel.jsx` and its test.

**Assumptions**

- A43. S09 names only the category groups. New step S24, "Reset paychecks.splits in replace_all", follows S09 in `apply-categories` (`backend/src/ynab/apply.rs`, `backend/tests/ynab_apply.rs`). S09 gets `0004_transaction_splits.sql` in Uses. The tests of S09 and S24 cover all of R-065: groups, split parts, `payee`, `pay_days`, `app_state`, sessions, and user B.
- A44. `link_set` on an existing key overwrites `altitude_id` and `payee_ynab_id` (landed). R-154 states it.
- A45. "Index in the delta" (R-069, D-18) is the position in that area's full record list, updates included, so gaps in `sort_order` are allowed. A user with no rows starts at 0. S08 does the same for groups and envelopes.
- A46. `archived` counters count every applied record with `archived=true`, new or updated. S08 tests this for groups and envelopes. The delta fixture of R05 closes a linked account and expects `accounts.archived` 1. `unknown_types` is copied unchanged from the mapping.
- A47. A stored report without a counter that a later version added is read with that counter at its default. S04, S08 and S10 put `#[serde(default)]` on their stats structs when they add fields. New requirement row.
- A48. Y03 replaces the landed `Http { status }` with `Http { status, id, name, detail }` and adds `TooLarge` and `Timeout { secs }` (R-027 needs the number in the text).
- A49. Y03 adds two files to its Files: `backend/tests/ynab_client.rs` (line 162 matches `Http { status }` without `..`) and `backend/tests/ynab_sync.rs` (the fake 401 body gets a `detail`, and the test checks the exact R-085 text).
- A50. The fake server keeps `start(status, body)` and gets a second constructor with a list of (path and query, status, body), as D-34 says. A request not in the list gets 404 with an empty body and is recorded. S11 adds it and gets `backend/tests/fake_ynab/mod.rs` in its Files. R05 uses it.
- A51. "No other copy of the token" (R-014) means not in the path, the query or any other header (landed).
- A52. Refused runs (`FirstSyncRequired`, `PlanChanged`, `Busy`, `Standby`) store nothing and keep the last outcome. A `Plan` error (R-088) is a failed run and stores its text. R-092 states both. A scheduler tick that hits `PlanChanged` sends no request, stores nothing and logs at `warn`.
- A53. A run that panics stores status `error` with the text `internal error`; the panic text is not stored. New step S23 in `sync-control`, before S13 (`backend/src/ynab/sync.rs`, `backend/src/routes/sync.rs`). The panic becomes a normal failed run, so it does not end the scheduler loop.
- A54. A run cut off by a server stop or crash stores no outcome. Its transaction rolls back, and the next scheduled run repeats the work. R-092 and ST-42 state this exception. Shutdown does not wait for a run.
- A55. Run instants are cut to whole microseconds when they are taken, so the stored times and the logged `duration_ms` agree on Linux. New step S22, first in `sync-control` (`backend/src/ynab/sync.rs`). The tests stay exact.
- A56. S11 removes `SyncError::NotConfigured`, because nothing returns it after plan selection exists, and gets `backend/src/routes/sync.rs` in its Files. Until then a replace without `YNAB_PLAN_ID` answers 404.
- A57. The rollback test on the 3rd transaction insert (R-085) stays in S07. S07 gets `backend/src/ynab/sync.rs#run_sync` and `backend/tests/fake_ynab/mod.rs` in Uses.
- A58. R-092 also names `updated_at`. The single log line per run stays under ST-42.
- A59. The full database text stays in `ynab_sync_state.last_error` and in the log. `GET` shows `database error`; a failed `POST` answers 500 `internal error`. R-103 and R-107 state this. The copied prefix in `routes/sync.rs` stays, because `sync_api.rs` fails if the two texts differ.
- A60. Every bad body answers 400: no body, wrong content type, invalid JSON, too large, unknown key. A wrong JSON object gets `body must be {} or {"replace": true or false}`; the other texts are not part of the contract. For a repeated key the last value wins. The architecture stops calling the body optional.
- A61. A hidden caller gets 404 before the body is read, also with a bad body (landed). R-102 states it.
- A62. The architecture lists the committed names and types: `SyncReport` (flattened stats), `SyncStatus`, `LastRun` and `BalanceDifference` in `ynab/sync.rs`; `u32` for `rounded_amounts` and `interval_minutes`; all `SyncError` texts; `YnabConfig::from_values`, `YNAB_BASE_URL` in `config.rs`, the 60 s timeout; `Debug` and `Clone` on `YnabConfig` and `Secret`. `LastRun.status` stays a `String`; ST-15 covers only kinds, modes and months.
- A63. M09 adds the missing refused month values to `model.rs`: non-digit year, non-digit month, wrong first separator.
- A64. The rare lost sandbox connection (`SSLRequest 0x00`) gets no design change. Reopen it if it fails a check twice in a row.
- A65. The size of M02, S02 and R02 needs no action, because no landed step changes.
- A66. No open entry in `conflicts.md` affects this revision. K2 is settled by A10 and D-38.
- A67. Review fixes made landed steps grow after their first commit: S17 254 to 353 lines, R01 238 to 343, S19 259 to 323, R02 335 to 382. The limit is 400. A step planned near or above 250 lines, tests included, is split in the plan.

## Addendum 2026-12-25: splitError contract

Goal: resolve the contradiction between R-127 and `splitError(amountCents, splits)`. No human question; no step changes.

**Assumptions**

- A68. R-127 covers only what the two arguments show: the part count first, then the sum, else `null`. The signature stays.
- A69. The three parent texts of D-15 (envelope, transfer, kind) come from the server (R-122) and, because offline mode has no server, from `localBudgetStore.js` (D-24, R-133). Step F08 adds the local check; F17 adds only the totals. F12 and F18 do not check the parent: `TransactionForm` already shows the error text that a save throws. R-143 is unchanged.
- A70. `splits` in `splitError` is always an array. The result for `null` or `undefined` is not part of the contract. A caller first decides whether there are parts to check, because `[]` gives the count text, but `[]` or `null` in an update removes the parts (D-15).
- A71. A part row of `expandSplits` has the fields that R-126 names. Every other field (`note`, `cleared`, `splits` and the rest) is not part of the contract. F13 and F17 read only the R-126 fields of a part row and do not expand the result again. R-126 is unchanged.

## Addendum 2026-12-25: SyncPanel behaviour

Goal: state what `SyncPanel` does during and after a run and while it reads the status. No human question; no new step.

**Assumptions**

- A72. From the click until the status read after the run has ended, all buttons and the tick box are disabled. The labels stay (as `Save` in `PaycheckForm.jsx`) and the panel shows `Syncing…`, because a run can take a minute. The dialog can still be closed.
- A73. The click that starts a run clears the tick, whatever the result, as `Clear` in `AccountManager` drops its confirmation before the call. A retry after a failed replace needs a new tick.
- A74. The status is read again after every run, successful or failed. The panel shows the last run and its counts from that status, not from the answer of `runSync`.
- A75. `onSynced(report)` is called once per successful run, before the status is read again, also when the panel was closed during the run. A failed run does not call it: the server rolled back. A successful run sends no toast; a failed run sends one toast with the server text and the default toast kind.
- A76. When the answer is lost (no connection, proxy timeout), the run can still commit on the server. The panel treats it as a failed run. The budget on show can then be old until it is loaded again; the status shows the outcome when it is next read.
- A77. The landed status has no `running` field, and none is added. A run of the scheduler or of another client is seen only as 409 `a sync is already running`, which is a failed run for the panel. The panel does not poll.
- A78. While the status loads the panel shows `Loading…`, as `BudgetView` does. `null` gives `YNAB sync is not available.`. A failed status read gives the error text in the panel and in a toast, as the budget forms do, and a `Try again` button. The disclaimer is shown in every state.
- A79. `BudgetView` answers `onSynced` with a reload for the month on show at that moment, and clears the envelope filter as `clearAccount` does, because a replace gives every envelope a new id.
- A80. F05 is near 250 lines with tests, so the rules for the status states and for a closed panel are in F15.
- A81. The last run is one line: `Last sync <time>: OK` for status `ok`, `Last sync <time>: failed` for `error`, then the error text. The database allows no other status. `<time>` is `finished_at` through the existing `fmtDeadline` (`lib/dates.js`): browser language and time zone, only the time for today, the year only when it is not the current year.
- A82. The panel shows 11 counters with fixed labels and order (R-176), then the unknown account types (A13) and the balance differences (A20). It leaves out the archived, payee and deleted-part counters, `transfer_counterparts`, `skipped_internal`, `allocations_deleted`, and `months.skipped`, which also counts internal categories and would look like a fault. `GET /api/sync/ynab` still has them all.
- A83. A counter that the report does not have gets no line, because `0` would say that the area was synced. A counter with value 0 is shown. The field names are those of the architecture `SyncReport`, so F16 needs no change when S04, S06, S08 and S10 land.
- A84. After the first sync a null plan name or `last_run` is possible only in the type: the server stores both with the first ok run. The panel leaves out the line and shows no placeholder. After a failed run `report` is null (R-092), so no counter is shown.

## Addendum 2026-12-25: third gap revision

Goal: close the requirement gaps in `.devteam/state/gaps/ynab-sync.md` (35 lines from wave 3). Guardrails and skeleton have landed; the chains of wave 3 are built or being built. M12 is held back and has not started.

**Q1.** In YNAB a user can move money between a budget account and a tracking account and divide that move over several categories. Altitude does not count a move between own accounts as spending (Q4). What does Altitude do with the division?

**Answer:** Show it as one plain move, without the division. The parts are not stored; they are counted in `transactions.splits_skipped` (shown as `Split parts skipped`). This limits the Q5 answer (split support) to transactions of kind `normal`, in line with D-15.

**Assumptions**

API and forms

- A85. The server uses the D-15 order: count, sum, envelope, transfer, kind; the first that applies wins (B05, B06).
- A86. On a row that keeps its parts, an update that sets `amount_cents`, `envelope_id`, `transfer_account_id` or `kind` is checked on the resulting row and refused with the D-15 text. An update that sets none of them is not checked. The local store does the same (B06, F08).
- A87. `splits: []` or `null` on create means "not split", as in an update. The count text applies from 1 part. The form leaves `splits` out for an unsplit new row, and sends `[]` when a split row becomes a transfer or a plain row. `splitError` does not change (B05, F08, F18).
- A88. A split transaction counts as 1 transaction, equal to the number in the list. Only the money sums use the parts (F13).
- A89. On a non-2xx answer, a timeout gives `Timeout` and an oversized body gives `TooLarge`; any other unreadable body keeps the status (R-024, R-026, R-027; as built in Y08).
- A90. No route deletes an account, envelope or group, and a replace deletes everything. After a manual SQL deletion the other parts stay, and the next edit of amount or parts gets the sum text.

Card payment envelopes (defect in R-046 and D-17)

- A91. Group name = the group in the export, else `Category.category_group_name` (S3-I150), else unknown. Another group: normal. `Credit Card Payments`: the account already linked, else a card account of that name in the export (open before closed or deleted, then export order), else normal. Unknown: an envelope that is already a payment envelope stays one, with its account; else normal. A linked account that the export shows as no longer a card does not count.
- A92. `Known.credit_accounts` is replaced by `Known.payment_categories` (YNAB category id to YNAB account id, read from linked payment envelopes). R-047 and R-066 change.
- A93. The archived flag and group of a payment envelope follow R-044, also when its category is internal (as built).
- A94. A group id without a link gives `group_id` null. R-044 is reworded; S26 tests it, also for a delta category whose internal group is absent.

Order and completeness of the apply step

- A95. Order: payees, transaction deletes, transaction upserts, split deletes, split upserts, payee renames. After an upsert, only the record's own one or two YNAB ids link to the row. If the other id had its own row, that row is deleted. `transactions.deleted` counts only rows that existed (S04, S05).
- A96. Each transfer pair gives exactly one record. With equal signs the smaller id is the key, and the row is written from the outflow account. A deleted side gives no category. When a delta holds one side only: the category of an on-budget side counts, also none; with only the tracking side, the existing envelope stays; if only the side that is not kept arrives, payee, note and cleared of the existing row stay.
- A97. A transaction that is the other side of a split part (R-057) also gives a delete of its id, so that an earlier row for it does not count twice.
- A98. The digest does not say whether YNAB sends all parts of a changed parent (S2-R4, S3-R8). Safe rule: an existing part keeps its `sort_order`; a new part gets the parent's maximum + 1, in export order. The M05 hint is not used by the apply step (S06).
- A99. A part whose parent link points to a deleted row is skipped and counted. Parts are stored only under rows of kind `normal` (Q1). `split_sum_mismatches` is counted from the database after the apply, because a delta with some of the parts gives false counts. Known limit of D-19: a split row that was cleared in Altitude and then changed in YNAB can come back without its unchanged parts; a replace repairs it.

Test tools

- A100. New chain `client-timeout`: T1 tests with a 100 to 500 ms timeout against a listener that never answers, and one that sends the header and stops. The result does not depend on machine speed. ST-39 gets this exception.
- A101. New chain `sandbox-wait`: `sandbox/run.sh` waits up to 30 s for a running container and never removes it. If it is still not ready, it prints the log and exits 1. Only `--fresh` removes a running container. A stopped one is replaced. A lost race on the container name leads to waiting, and a Docker error is not read as "no container".
- A102. New chain `app-test-speed`, step F19: `Heatmap.jsx` with CSS classes for the cells, `React.memo` and one date formatter; same look and tooltips; figures before and after in the commit (ST-19). The timeouts of `App.test.jsx` come from CPU work under load; the limit stays 5000 ms.

As built, to be stated in the requirements

- A103. A transfer pair adds at most 1 to `rounded`; a deleted row adds nothing; kept side deleted and other side live gives only the delete; amount 0 without a counterpart id stays on its own account; `transfer_transaction_id` without `transfer_account_id` is a plain transaction; date, note, payee and cleared come from the kept side, or from the side present (R-051, R-053 to R-055, R-059, R-062).
- A104. A 2xx `/plans` body without `plans` gives `Parse` (S3-I75, D-38). The default "absent YNAB arrays are empty" covers the plan export only.
- A105. Groups with equal `sort_order` and `created_at` keep the server order; an archived group that has rows keeps its heading (R-128).
- A106. `last_run.status` `error` with a null error shows `Last sync <time>: failed` and no second line (R-138). `BudgetView` handles its own reload error with a toast, so `onSynced` never throws (F14).
- A107. The rare lost sandbox connection gets no design change (A64). Reopen it after two failures in a row.
- A108. M12 is reworded instead of adding steps to `transfer-sides` for the same work: it gives the delete of A97 and does not count split sums (A99).
- A109. S11 corrects the two comments that R06 made false (`backend/src/routes/sync.rs`, `backend/tests/sync_api.rs`); `sync-control` goes after `error-text`.

## Addendum 2026-12-27: fourth gap revision

Goal: close the requirement gaps in `.devteam/state/gaps/ynab-sync.md` (30 lines from waves 3 and 4) and two faults found by reading the design against the built code. No question for the human was open: the points that a user can see follow from earlier answers.

**Two faults**

- CSV import: the account history (`GET /api/transactions?account_id&through` and the local `accountRowsThrough`) and `balanceDelta` leave out a split part that is a transfer to the asked account, but `budget_account_totals` counts it. The import then sets a wrong starting balance.
- Edited splits: an update with `splits` gives every part a new id, and F21 as planned sends `splits` on every save. The YNAB links of the parts are then lost, and the next YNAB change of the row adds its parts beside the old ones, so envelope spending counts twice.

**Assumptions**

- A110. An account's CSV reconciliation counts split parts that are transfers to that account: server, local store and `balanceDelta`. Rows without parts give the same result as before.
- A111. The server uses the D-15 order also for a kept row. With 1 part left, any update that R-196 checks gets the count text, also when the new amount equals that part. The R-197 example gets this text, plus a case with 3 parts of which 2 stay (sum text).
- A112. The server gives each part a new id, sets `sort_order` to its position from 0, and returns the parts in input order. It ignores `id` and `sort_order` from the caller. This equals the local store.
- A113. A change of direction in the form negates all parts, transfer parts included. The figures on screen stay the same.
- A114. A change of the amount leaves the parts. The editor shows the remaining amount, and saving is blocked until it is 0.
- A115. The form negates the parts whenever the sign that the editor sees changes, also when the amount goes from empty to a value or back. `SplitEditor` does not change for this.
- A116. The form offers the split only for kind `normal`. A `Split` button starts with two empty parts and hides the envelope choice. When the last part is removed, the envelope choice returns with its earlier value.
- A117. The details of F12 stand as built, also `Transfer: unknown account`: amounts take the sign of the transaction and a leading minus means the opposite sign; a transfer part shows `Transfer: <account>` and is not created in the editor; the envelope choices are those of `TransactionForm` plus the part's own envelope; the `splitError` text is shown by `TransactionForm`. R-143 states them.
- A118. When a sync brings parts for a row, the parts of that row without a YNAB link are deleted first and counted in `splits_deleted` (YNAB overwrites the rows it created). A YNAB change that brings no parts leaves the user's division. Known limit: if YNAB sends only some of the parts, the others are missing until a replace, and `Split sums that differ` shows it. R-073 is reworded.
- A119. The form leaves `splits` out when the parts were not changed. A change of note or payee then keeps the YNAB links (R-199).
- A120. The test connection failure is a closed connection: sqlx 0.8.6 reports a read of 0 bytes as 0x00. `sslmode=disable` would only move the error, so it is rejected. The test helper tries a lost connection again, at most 5 times with a short pause, and prints a line each time, in the three places of `backend/tests/common/mod.rs` where it can occur: first connect, pool, `drop_db`. Other errors fail at once. ST-39 gets this exception. The cause (port forwarding of Docker) is likely, not proven.
- A121. After a split is saved, the over-limit toast is checked for the envelope of each part. The envelope filter reads the parts of a split row, not the envelope of the parent.
- A122. F18 and F21 move with their IDs to a new chain `split-form` after `budget-ui` and `split-api`; `budget-ui` goes after `budget-api`. Groups, assigned amounts and the sync button do not wait for `split-api`.
- A123. These API answers stay as on the other routes: 422 plain text for a bad body, an empty name is stored, `null` keeps a non-null value, axum's text for a repeated parameter, and the month forms that `month_range` accepts today. The app never sends any of these.
- A124. The CSV import route ignores a `splits` key of any type (R-125 gets an example with a text value).
- A125. A transfer with the payee `Starting Balance` stays a transfer (R-060; M15 gets the test).
- A126. A failed status read after the panel is closed still sends its toast (R-172).
- A127. A paused container ends `run.sh` with Docker's text and exit 1. If another process is still removing the container, the script can end with exit 1 after 30 s; the next start works.
- A128. The local store does not check that a `group_id` exists, because the form offers only existing groups. The text for an unknown group is `Category group not found.` A saved envelope without `group_id` is shown under `Other`.
- A129. Heatmap tooltips use the time zone of the page load until a reload (D-61).
- A130. "Existing test files unchanged" (R-146) means the files that existed before this design.

**Dropped, no effect for the user:** the mounted ref in `SyncPanel.jsx`; one failed `SyncPanel` test on a sleeping Mac; the test of an error thrown by `onSynced` (R-200, D-62); the unused import in `Heatmap.jsx`; the padded month in `/api/allocations` (solved in B03); the test of typed text after a removal in `SplitEditor`.

## Addendum 2026-12-27: fifth gap revision

Goal: close the requirement gaps in `.devteam/state/gaps/ynab-sync.md` (20 lines from waves 3 and 4). No question for the human was open.

**Fault:** sqlx returns a connection to the pool in a spawned task, so `migrate` can ask for a second connection before the first is back. The test pool then opens a new one without the retry of D-69, and a loss there fails the test. A real t0 failed this way. Measured with a proxy that closes 3 % of the connections: 4, 2 and 4 failed tests in three runs with the present code, none in three runs with the cure of A134.

**Assumptions**

- A131. A lost connection is recognised by the start of the sqlx text, because sqlx adds its source location. Each of the 6 tries that is lost prints a line, numbered 1 to 6. The count check in the server error test stays (D-69, R-208).
- A132. The amount of a deleted side in the export still helps to choose the side that keys the pair (D-12, R-179).
- A133. A transfer side whose counterpart is in the export but does not point back can give no record and no counter: this is malformed data (S3-I258, S3-D37). The balance check shows the difference, in a delta only for an account that is in the export. ST-28 gets this exception.
- A134. A test pool has 4 connections, all opened by `new_database` at the start, each with the retry; a full pool opens no new one. A test that needs more than 4 at once fails with `PoolTimedOut`. The two standby tests use the same helpers. Not covered: a connection that breaks after it was opened, and a loss in the middle of a statement.
- A135. The sandbox allows 300 connections, because three checks at once could reach the present limit of 100. A running container keeps the old limit until one `sandbox/run.sh --fresh`; until then all tests work as now.
- A136. `YnabClient::new` runs before the plan check. It sends no request; only the order of two errors changes.
- A137. After a panic, a new run can get `Busy` for a moment. Nothing is stored or lost, and the next run works.
- A138. A panic in the log line after the commit would show `failed` for a good run. Data and knowledge stay correct (D-45).
- A139. The default panic hook may write the panic text to the server log. The sync code builds no panic text from the token or budget data (ST-03, R-162).
- A140. If the lookup of the sync user fails, `tick` returns `Ran(Err(Db))` with one `warn` line. A skip writes no line. When a tick takes longer than the period, the next one follows at once and the one after it waits a full period (R-095, R-097).
- A141. One ignored 1 s timeout test stays at T3, because it proves the seconds in the text (G-23, R-027).
- A142. `run_every` needs a period above 0. `should_start_scheduler` ensures it (R-110).
- A143. Tokio `time` comes through axum, reqwest and sqlx. If it were ever missing, the build would fail, not the running server.
- A144. A 404 from `GET /plans` ends the run with `YNAB HTTP 404 (<id> <name>): plan not found`. `no YNAB plan found` is for a 200 answer with an empty list. Both answer 502 and change no budget data (S3-I4, R-022, R-088).

**Rejected:** a retry around `migrate`, because it does not cover the statements after it.

**Dropped, no effect for the user:** the pattern in the group test of `stores.test.js`; the wrong comment in `map_transactions.rs:1013`; the test of typed text after a removal in `SplitEditor`.

## Addendum 2026-12-27: sixth gap revision

Goal: close the requirement gaps in `.devteam/state/gaps/ynab-sync.md` (18 lines from the chains apply-transactions, split-api, budget-ui, sandbox-wait and card-payments). No question for the human was open.

**Faults, cured by new steps:** in `BudgetView` a late answer for one month can show its rows under another month, and the error screen stays after a successful `Try again` or sync. Both are older than this design; a sync makes them more likely. Chain `month-view` (F25, F26) cures them.

**Tests added:** two updates of one split row at the same time (B10, chain `split-lock`); a transfer whose row is linked only to the other id (S05, in the fix round of apply-transactions); the links of parts that are gone stay (S34).

**Assumptions**

- A145. `payees_deleted` counts only payees that were in the cache. `payees_upserted` counts every payee record, changed or not (R-080).
- A146. A blank name for a new group does nothing. The group choice offers the active groups and the present group of the envelope, also when that one is archived (R-141).
- A147. A refused envelope save shows the error toast, and the unsaved value stays on screen until the next reload. The form rarely sends a value that the server refuses, so the usual cause is a lost connection, and a reload would fail too. A real undo needs a history per field, because the name is saved at each key press.
- A148. If an account or envelope was deleted by direct SQL and its link stayed, a run that uses the link fails, changes nothing and stores the error. `Replace everything` cures it. No API route deletes accounts or envelopes (R-074, R-075).
- A149. For a reference of 0 or less with spending, the bar is empty and `over` shows spent minus reference. The labels `assigned` and `avg` stay muted (R-142).
- A150. A delete of one side of a transfer removes all links of its row, also when the row is already gone. A later record of the other side makes a new row (R-077, R-190).
- A151. If another process removes the new container before its start, `run.sh` waits for the next one. With none, it ends with exit 1 after 30 s (extends A127; R-206).
- A152. PATCH on an unknown transaction, or on one of another user, answers 404 before the `splits` are checked. A body that axum cannot read still gets 422 (R-122, R-123).
- A153. The link of a part stays when the row or the part is deleted or replaced outside the sync. It only tells the mapping that this YNAB id is a split part, and that stays true, so a later delta with only the other side of the part adds no row. Without the link that delta would add a second row, and the money would count twice on the account of the split (D-72).
- A154. When the own id of a transfer has no row and the other id has one, that row is kept and updated; S05 tests it. When the other id of a transfer had its own row with parts, that row goes with its parts and their links. When a pair becomes two plain transactions, the first in export order keeps the old row; its values are overwritten (R-076, R-189).
- A155. The setup screen offers the sync with a button `Sync with YNAB`. It opens the panel in the existing modal with `Close` (R-139).
- A156. Exception to R-191, accepted: a transfer side is alone, its amount is above 0, its counterpart is in the export with `deleted=true` and an amount of 0 or more, and the live side has the smaller id. The record is then written from the other account, and the envelope rule reads the on-budget flag of that account. Only the envelope of an existing row can be wrong; account, amount and date are right.
  - It needs a live transfer that names a deleted transaction as its other side, and a row that is not linked to that transaction; else the delete removes the row first (D-54) and the new row takes the category.
  - S3-D37 defines the field as the transaction on the other side of the transfer. The digest does not state the amount of a deleted transaction, so an amount of 0 is possible, but that alone does not cause the case: when YNAB sends both sides as deleted, both give a delete. No digest item shows that real data has the case, and none excludes it.
  - The next change of the live side, in an export without the deleted one, or a replace sets the envelope right. A field for the account of the side in `TransactionRecord` is not planned.
- A157. If the account of the only live side has no link, the envelope stays. A new link takes the payee id that the links of the row already hold (R-191, R-192).
- A158. Known limit, found in this revision: the mapping knows only parts that were stored. A YNAB starting-balance transaction that is split and has a transfer part is stored without its parts (D-58). A later delta with only the other side of that part then adds a transfer row, and that amount counts twice on the account of the split. Accepted as very rare. D-58 states how the user notices it.

**Rejected:** deleting the links of parts that are gone (A153); a reload after a refused envelope save (A147).

**Dropped:** the test comment in `map_categories.rs` that cites R-046, because it has no effect for the user and its chain is built. A text in `splits` of `POST /api/transactions` was already answered by A123 (422 with the text of axum).

## Addendum 2026-12-27: seventh gap revision

Goal: close the requirement gaps in `.devteam/state/gaps/ynab-sync.md` (10 lines from the chains budget-ui, apply-transactions, sandbox-wait, apply-splits, apply-months and apply-categories) and check that `sync-api` switches on the whole sync. No question for the human was open.

**Check of `sync-api`:** no link in the code is missing. Three proofs were too weak and one order was missing:

- R03: no check failed when `serve` did not start the scheduler, or when it took minutes as seconds (A167).
- R04: the proof looked for one variable in one of the two compose files (A168).
- R08: the end-to-end delta had no renamed payee and no changed month amount (A169).
- `sync-api` could land before `split-form` (A170).

**Tests added:** an archived group is not in the group choice (F24).

**Assumptions**

- A159. The help text of `EnvelopeManager` says that a blank limit uses the amount assigned for the month, or the three-month average when there is none. An assigned amount of 0 counts as assigned (R-142, R-224, D-21).
- A160. `SyncPanel` shows `Split parts deleted: <n>` between `Split parts updated` and `Split parts skipped`, because a sync can delete parts that the user entered by hand (A118). R-176 then has 12 counters. This changes A82 for this one counter.
- A161. The line counts all deleted parts and does not say which ones the user entered. The panel shows only the last run, so the next scheduled run replaces the line; the server log keeps the counters of each run.
- A162. An existing part whose record names another parent moves to that parent and keeps its `sort_order`, also when a part there has the same one. Only the order on screen can be affected (R-078, D-56). No test.
- A163. `allocations_deleted` counts the rows that the run removes, also by a month delete. A delete record of a linked envelope without an allocation counts in no counter (R-072).
- A164. A payee renames rows only when the cache held it with another name before the run. A payee without a cache row renames nothing (R-080, D-32).
- A165. A148 also holds for category groups: a run fails when it brings an envelope of a group that was deleted by direct SQL, but not the group itself. When it brings the group, the group is made again. No API route deletes groups (R-070).
- A166. No test is added for these points:
  - A record whose own link names a deleted row while its other id has a live row (S05): with either row the result is one row with the values of the record; only the row id differs.
  - The update of a linked group or envelope with a sort hint (S08, S26): no run reaches it, because a replace deletes the links first and a delta has no hint.
  - The key that keeps `SyncPanel` mounted across the first sync (F14): without it the panel only reads its status again.
  - The arguments of `docker run` and `pg_isready` in `sandbox/run.sh` (T01): a wrong one makes the backend tests fail at once. Only the binding to `127.0.0.1` stays unproved, and the sandbox holds test data only.
- A167. `scheduler_period` decides if the scheduler starts and with which period; it replaces `should_start_scheduler` of A142. The private `start_scheduler` in `main.rs` starts the loop. When `serve` does not call it, Clippy stops the build with a dead-code error (R-110, D-73).
- A168. The proof of R04 gives each of the four variables its own value and looks for it in the output of `docker compose config` for both compose files (R-111).
- A169. The end-to-end delta covers all four apply areas, a payee rename and a deleted split part. Both runs go through `POST /api/sync/ynab` (R-113).
- A170. `sync-api` goes after `split-form`. Until F23 has landed, a CSV import after a sync can set a wrong starting balance (A110). This costs no time, because `split-form` is already one wave earlier (D-25).
- A171. Known limit: Cloudflare ends a request after 125 s, and only an Enterprise plan can change that (https://developers.cloudflare.com/support/troubleshooting/http-status-codes/cloudflare-5xx-errors/error-524/). When a run takes longer, the panel shows an error toast, but the run goes on and stores its result. The user reloads the page later and opens the panel again. This is unlikely: a YNAB request ends after 60 s (R-027), and a replace with 10 000 transactions must finish in 60 s (R-098). `backend/README.md` names the limit (R-112).

**Rejected:** a list of the deleted parts in the report, because it would need a new report field and YNAB is the source of truth for the rows that it created (Q2, A118).

## Addendum 2026-12-27: eighth gap revision

Goal: close the requirement gaps in `.devteam/state/gaps/ynab-sync.md` (3 lines from the chains apply-transactions and test-pool). No question for the human was open.

**Assumptions**

- A172. Exception to R-081 and ST-27, accepted: a change set holds the delete of `b` and a transfer record `a` that names `b` as its other side. Each apply deletes the row and inserts it again, so its id, `created_at` and links differ after a second apply; account, amount, date, payee, note and cleared are equal.
  - The app does not apply a change set twice: data and knowledge are stored in one transaction (D-9), and a replace deletes the rows first. Only a repeat by YNAB can cause it.
  - What the user entered in payee, note, cleared, kind or parts is not lost through the exception: an update of the row overwrites or deletes it too (D-19, R-194). `import_hash` is empty on rows that the sync made.
  - One value can be lost: the envelope of the row, when `a` is on a tracking account. An update would leave it (R-191). The transfer form of the app cannot set it, so it comes from YNAB, from the API, or from a row that the user first changed to `Spending / income`. After the delete of `b` the empty envelope is right for YNAB, because the category was that of `b` (R-180).
- A173. `transactions.transfer_counterparts` is in the report and in the stored report (R-091, ST-28). The panel does not show it (R-176, A82). R05 adds it, because its test checks every key of the report. A step of its own would be the seventh of `sync-api`, whose steps fall into independent groups, and `chains.sh --strict` refuses that.
- A174. The standby test in `ynab_scheduler.rs` makes its second pool with `full_pool` (R-218). R03 changes it, and `sync-api` goes after `test-pool`.

**Rejected:** a sync that skips the delete of `b` when a record of the same change set names `b`. The row would keep the envelope of the deleted side when `a` is on a tracking account, against R-180.
