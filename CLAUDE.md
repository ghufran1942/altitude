# Project guide for agents

Keep this file short. It is a map; details live in the files it points to.

## Commands

- Full check (t1): `CHECK_T1` in `.devteam/config`. `/devteam:check` runs it; `/devteam:check t0` runs the per-step check.
- Test database: `sandbox/run.sh` (Ubuntu + PostgreSQL 16 in Docker, port 55432). Schema tests: `sandbox/test-db.sh`.
- Run the frontend: `cd frontend && npm ci && npm run dev`. Tests: `npm test` (Vitest). Build: `npm run build`.
- Whole stack: `deploy/compose.yml`; end-to-end test: `deploy/smoke-test.sh`; failover rehearsal: `deploy/ha-test.sh`. See `deploy/README.md`.
- Main server: root `compose.yml` (includes `deploy/` and `affine/`; one project, `altitude`; each keeps its own `.env`). The tunnel runs on its own: `tunnel/compose.yml`.
- AFFiNE (notes): `affine/compose.yml`; backup and restore rehearsal: `affine/backup-test.sh`. See `affine/README.md`.
- Run the backend: see `backend/README.md`. Tests: `cd backend && cargo test`. One test: `cargo test --test api budget_round_trip`.

## Where things are

- `frontend/` - React app (Vite, PWA, Capacitor). `backend/` - Rust API (Axum, sqlx). `database/` - PostgreSQL schema (`migrations/`), image, tests. `sandbox/` - local test database. `deploy/` - Docker Compose for the servers. `affine/` - self-hosted AFFiNE; shares no network, database or settings with Altitude. `tunnel/` - Cloudflare Tunnel for both. `offsite/` - copies both stacks' backups to the cloud server; test: `offsite/test.sh`.
- `docs/reference/` - seed documents chosen by a human. Agents never edit them and, after the digest exists, never read them.
- `docs/reference/digest/` - the digest of those documents: `QUICKREF.md` (topic -> card), `cards/` (formulas, constants, required behaviours, with item IDs), `sources/` (every item with its locator). Cite item IDs (`S1-F03`). Only the digester edits it.
- `GLOSSARY.md`, `docs/adr/` - domain terms and settled decisions, if present.
- `docs/design/<slug>/` - `decisions.md`, `standards.md`, `architecture.md`, `requirements.md`, `guardrails.md`, `plan.md`. Read them before changing a component.
- `REVIEW.md` - review rules. Agents do not edit it.
- `.devteam/config`, `.github/workflows/` - checks and CI. Only the integrator edits them.
- `.devteam/worktrees/`, `.devteam/state/` - agent worktrees, logs, digests of landings, metrics. Not committed.

## Pipeline

`/devteam:run <slug> <goal>` runs every stage and repeats until everything has landed or a human is needed:

| # | Stage | Output |
| --- | --- | --- |
| 0 | Digest references | `docs/reference/digest/` |
| 1 | Questions | `decisions.md` |
| 2-6 | Standards, architecture, requirements, guardrails, plan | one commit each on `design/<slug>` |
| 7 | Guardrail chain | lint config, architecture tests, CI jobs |
| 8 | Build | `chain/<slug>/<chain>`, one commit per step: tests from a tester, code from an implementer |
| 9 | Review | structured git note per chain |
| 10 | Integrate | `integration/<slug>`, CI |
| 11 | Land | one merge per chain on the default branch |

Single stages: `/devteam:design`, `/devteam:build`, `/devteam:integrate`, `/devteam:land`, `/devteam:status`.

## Rules

- One step, one commit, inside the step's Files. Anything else is reported, not changed.
- Every commit passes the check, so it can be reverted alone.
- Fix the code, not the check. Never skip or weaken a test.
- Follow `docs/design/<slug>/standards.md`. Formulas and constants come from digest cards, cited by item ID.
- Know why code exists before removing it. Keep observable behaviour of public interfaces unless a requirement changes it. No abstraction with one caller. Plain code over clever code. Measure before optimizing.
- Knowledge goes in the repository (design docs, digest, this file), not in chat.
- Output: results, tables, commands and status. No narrative.
- Language: plain technical English for replies and documents written for people: ASD-STE100 and Orwell's six rules. The devteam plugin gives every session the full rule (`standards/language.md`); a copy is in `.claude/output-styles/engineering.md`.

## Conventions

TODO: language version, formatter, naming, error handling.
