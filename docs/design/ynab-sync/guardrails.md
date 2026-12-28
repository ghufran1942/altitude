# ynab-sync: guardrails

Tiers: T0 each step (`CHECK_T0`, `T0_BUDGET` 120 s); T1 chain tip, merge, landing (`CHECK_T1`, `T1_BUDGET` 600 s); T2 integration commit in CI (`.github/workflows/ci.yml` jobs `t1`, `t2`, `steps`), gates landing; T3 CI job `t3`, nightly from `main` and manual (`workflow_dispatch`) from `budget-v2`, reports only.

| ID | Invariant | Tier | Mechanism | Exists |
| --- | --- | --- | --- | --- |
| G-01 | ST-20: Rust code is formatted by `rustfmt` | T0 | `cargo fmt --check` in `CHECK_T0` and `CHECK_T1` | yes |
| G-02 | ST-21: Clippy default lints are errors | T0 | `cargo clippy --all-targets --locked -- -D warnings` in `CHECK_T0` and `CHECK_T1` | yes |
| G-03 | ST-13: no `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!` outside tests | T0 | `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::todo, clippy::unimplemented))]` in `backend/src/lib.rs` and `backend/src/main.rs`, run by the Clippy command of G-02 | yes |
| G-04 | ST-08: no floating-point arithmetic in the backend | T0 | `#![cfg_attr(not(test), deny(clippy::float_arithmetic))]` in `backend/src/lib.rs` and `backend/src/main.rs`, run by G-02 | yes |
| G-05 | ST-11, ST-12: backend pure modules have no I/O, clock, environment, randomness, globals or interior mutability | T0 | `backend/tests/arch.rs` (`cargo test --test arch`), scans the pure list of `standards.md` | yes |
| G-06 | ST-09: YNAB wire types read no `_currency` or `_formatted` field and no float | T0 | `backend/tests/arch.rs`; substring match on all of `wire.rs`, test names and comments included (decisions.md A42) | yes |
| G-07 | ST-26: `apply*.rs` neither holds a pool nor opens or commits a transaction | T0 | `backend/tests/arch.rs` | yes |
| G-08 | ST-02: the YNAB base URL is in one `backend/src` file and in no backend test | T0 | `backend/tests/arch.rs` | yes |
| G-09 | ST-11, ST-12: frontend pure modules have no I/O, clock, randomness, non-relative imports or top-level mutable bindings | T0 | `frontend/src/lib/budget/arch.test.js` (Vitest, `npm test`) | yes |
| G-10 | ST-37: `localBudgetStore.js` exports every `budgetStore.js` export, plus only `seedSampleBudget` and `clearLocalBudget` | T0 | `frontend/src/lib/budget/arch.test.js` | yes |
| G-11 | Tests of the units affected by a step pass; the frontend builds; schema tests pass; the sandbox start script passes its test (R-203 to R-207, from T01) | T0 | `CHECK_T0` (`npm test`, `npm run build`, `cargo test`, `sandbox/test-db.sh`, which runs `sandbox/run-test.sh`) | yes |
| G-12 | NFR R-093: a sync run sends 1 YNAB request, 2 with plan selection | T1 | `cargo test --locked` in `CHECK_T1` (test written by the step that has R-093) | yes |
| G-13 | NFR R-026, R-027: 128 MiB body limit, 60 s timeout from the environment, timeout behaviour against a silent local listener (from Y09, ST-39 exception) | T1 | `cargo test --locked` in `CHECK_T1` | yes |
| G-14 | Full check: format, lint, all tests, builds of the three images, smoke and failover tests | T1 | `CHECK_T1` through `/devteam:check` and CI job `t1` | yes |
| G-15 | CLAUDE.md: every commit passes the check, so it can be reverted alone | T2 | CI job `steps` runs `CHECK_T0` at every step commit of `integration/**`; `STEP_CHECK=1` | yes |
| G-16 | CLAUDE.md: one step, one commit, inside the step's Files | T0 | `step.sh` and `guard-files.sh` of the devteam plugin at each step commit | yes |
| G-17 | CLAUDE.md: never skip or weaken a test; keep observable behaviour of public interfaces; no abstraction with one caller; measure before optimizing; formulas and constants cited by digest item | T1 | Chain review against `REVIEW.md` "Always" rules before landing | yes |
| G-18 | ST-03 support: no secret is committed (`YNAB_TOKEN` stays in `deploy/.env`) | T2 | gitleaks in CI job `t2` | yes |
| G-19 | Dependency audit | T2 | `npm audit --audit-level=high --omit=dev` and `cargo audit` in CI job `t2` | yes |
| G-20 | ST-40: every backend dependency has an allowed licence | T2 | `cargo deny check licenses` with `backend/deny.toml`, new step in CI job `t2` | yes |
| G-21 | Coverage floor for the backend | T2 | `cargo llvm-cov --locked --fail-under-lines <floor>` in CI job `t2` after `sandbox/run.sh`; floor = line coverage of `budget-v2` measured when the step runs, rounded down to a multiple of 5 | yes |
| G-22 | Mutation testing of changed backend files | T2 | `cargo mutants --in-diff <diff of the integration branch against origin/budget-v2>` in CI job `t2` after `sandbox/run.sh`; a missed mutant fails the job; `budget-v2` is on `origin` since 2026-12-24 (decisions.md Addendum 2026-12-24, Q1) | yes |
| G-23 | NFR R-097, R-098: scheduler period, 10 000-transaction run in at most 60 s; R-027: a timeout of 1 s gives the text with `1 s` | T3 | CI job `t3` runs `sandbox/run.sh` and `cargo test --release --locked -- --ignored` in `backend/` | yes |
| G-24 | CI runs on the pipeline's default branch `budget-v2`, not only on the repository default branch `main` (v1 code) | T2 | `.github/workflows/ci.yml`: `budget-v2` in `on.push.branches`, so jobs `t1` and `t2` run on each push to `budget-v2`; the `t2` job `if` accepts `github.ref_name == 'budget-v2'`; the `steps` job sets `DEFAULT: budget-v2` as its base | yes |
| G-25 | T3 tests the code of `budget-v2` | T3 | CI job `t3` runs on `workflow_dispatch` dispatched from `budget-v2` and checks out the dispatched ref (no `ref:` override); the nightly `schedule` runs `main`'s copy of `ci.yml` and stays unchanged (decisions.md Addendum 2026-12-23) | yes |
| G-26 | G-19 exception: `cargo audit` ignores only advisories of crates that are in `backend/Cargo.lock` but in no build; each ignored ID has a comment that names the crate and states that it is not compiled; an entry is removed when the lock file no longer holds the crate | T2 | `[advisories] ignore` in `backend/.cargo/audit.toml`, read by `cargo audit` in `backend/` in CI jobs `t2` and `t3`: RUSTSEC-2026-0459 (libsqlite3-sys 0.30.1, sqlx-sqlite), RUSTSEC-2023-0071 (rsa 0.9.10, sqlx-mysql) (decisions.md Addendum 2026-12-23, cargo audit) | yes |
| G-27 | ST-31: no database text in a client answer on any route | T0 | `cargo test --locked` in `CHECK_T0` and `CHECK_T1` (tests written by the steps that have R-103, R-107 and R-160) | yes |
| G-28 | NFR R-202: `App.test.jsx` run time at least 10 % lower after F19 | T1 | Figures before and after in the commit message of F19 (ST-19), checked in the chain review; no timed check, because the run time depends on machine load | yes |
| G-29 | R-208, R-209, R-218, ST-39 exception: the test helper tries only a lost database connection again, at most 5 more times, and only at the connect; all 4 connections of a test pool are open at the start | T0 | `cargo test --locked` in `CHECK_T0` and `CHECK_T1` (test `backend/tests/common_connect.rs`, written by steps T02 and T04) | yes |
| G-30 | R-222, R-223, D-72: no amount counts twice because two updates of a split row overlap or because the link of a gone part is deleted | T0 | `cargo test --locked` in `CHECK_T0` and `CHECK_T1` (tests in `backend/tests/budget_splits.rs` and `backend/tests/ynab_apply_transactions.rs`, written by steps B10 and S34) | yes |
| G-31 | R-110, D-73: `serve` starts the scheduler, with a period in minutes | T0 | `cargo clippy --all-targets --locked -- -D warnings` (G-02) fails on `start_scheduler` without a caller; `cargo test --locked` runs the unit tests of `scheduler_period` and `start_scheduler`, written by step R03 | yes |
| G-32 | R-111: both compose files pass the four `YNAB_*` variables to the backend | T0 | Proof of step R04 with `docker compose config`; the chain review checks a later change to these files | yes |

## Guardrail steps

No row has `Exists: no`. The rows below were built by chain `guardrails`, which has landed (`b91db25`); no guardrail step is open.

| Step | Rows |
| --- | --- |
| Z01 | G-03, G-04 |
| Z02 | G-05, G-06, G-07, G-08 |
| Z03 | G-09, G-10 |
| Z04 | G-20 |
| Z05 | G-21 |
| Z06 | G-22 |
| Z07 | G-23, G-24, G-25 |
| Z08 | G-26 |
