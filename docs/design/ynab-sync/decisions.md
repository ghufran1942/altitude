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
