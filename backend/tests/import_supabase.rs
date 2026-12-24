//! The Supabase data migration, against a fake Supabase database built from
//! the real v1 schema files in database/legacy-supabase/.

mod common;

use altitude_backend::import::{import_supabase, TableReport};
use common::{new_database, spawn, superuser_url, token};
use reqwest::StatusCode;
use serde_json::json;
use sqlx::PgPool;

/// The parts of Supabase the v1 schema files need, then the files themselves.
async fn fake_supabase(pool: &PgPool) {
    sqlx::raw_sql(
        // Roles belong to the server, not the test's database, and the tests
        // run in parallel: a check-then-create can race. Create, and accept
        // "exists" (duplicate_object) or a lost race (unique_violation).
        "do $$ begin
           create role authenticated nologin;
         exception when duplicate_object or unique_violation then null;
         end $$;
         create schema auth;
         create table auth.users (
           id uuid primary key,
           email text,
           encrypted_password text,
           created_at timestamptz default now(),
           updated_at timestamptz
         );
         create function auth.uid() returns uuid language sql stable as $f$ select null::uuid $f$;
         create publication supabase_realtime;",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::raw_sql(include_str!("../../database/legacy-supabase/schema.sql"))
        .execute(pool)
        .await
        .unwrap();
    sqlx::raw_sql(include_str!(
        "../../database/legacy-supabase/budget-schema.sql"
    ))
    .execute(pool)
    .await
    .unwrap();
}

const U1: &str = "11111111-1111-1111-1111-111111111111";
const U2: &str = "22222222-2222-2222-2222-222222222222";
const CHECKING: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const CARD: &str = "aaaaaaaa-0000-0000-0000-000000000002";
const FOOD: &str = "eeeeeeee-0000-0000-0000-000000000001";

async fn seed(pool: &PgPool) {
    let hash = bcrypt::hash_with_result("old-password-1", 4)
        .unwrap()
        .format_for_version(bcrypt::Version::TwoA);
    sqlx::query(
        "insert into auth.users (id, email, encrypted_password) values
           ($1::uuid, 'Owner@Example.com', $3),
           ($2::uuid, 'oauth@example.com', null)",
    )
    .bind(U1)
    .bind(U2)
    .bind(hash)
    .execute(pool)
    .await
    .unwrap();
    sqlx::raw_sql(&format!(
        "insert into public.app_state (user_id, data, writer_id) values ('{U1}', '{{\"nodes\": [1, 2]}}', 'w1');
         insert into public.accounts (id, user_id, name, kind) values
           ('{CHECKING}', '{U1}', 'Checking', 'checking'),
           ('{CARD}', '{U1}', 'Card', 'credit');
         insert into public.envelopes (id, user_id, name, icon, limit_cents) values
           ('{FOOD}', '{U1}', 'Food', '🛒', 30000);
         insert into public.transactions (user_id, account_id, date, amount_cents, envelope_id, kind, import_hash) values
           ('{U1}', '{CHECKING}', '2026-01-05', -1200, '{FOOD}', 'normal', 'h1'),
           ('{U1}', '{CARD}', '2025-12-31', -2000, null, 'starting', null);
         insert into public.transactions (user_id, account_id, transfer_account_id, date, amount_cents, kind) values
           ('{U1}', '{CHECKING}', '{CARD}', '2026-01-10', -300, 'transfer');
         insert into public.allocations (user_id, month, envelope_id, amount_cents) values
           ('{U1}', '2026-01', '{FOOD}', 30000);
         insert into public.paychecks (user_id, payee, pay_days, splits) values
           ('{U1}', 'Job', '[{{\"day\": 15, \"amount_cents\": 1000}}]', '[]');"
    ))
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn imports_users_and_data_and_is_safe_to_repeat() {
    let (source, source_guard) = new_database(&superuser_url()).await;
    fake_supabase(&source).await;
    seed(&source).await;

    let app = spawn().await;

    let report = import_supabase(&source, &app.pool).await.unwrap();
    let expect = |table, read, inserted| TableReport {
        table,
        read,
        inserted,
    };
    assert_eq!(
        report,
        vec![
            expect("users", 2, 2),
            expect("accounts", 2, 2),
            expect("envelopes", 1, 1),
            expect("transactions", 3, 3),
            expect("allocations", 1, 1),
            expect("paychecks", 1, 1),
            expect("app_state", 1, 1),
        ]
    );

    // Running it again copies nothing.
    let again = import_supabase(&source, &app.pool).await.unwrap();
    assert!(again.iter().all(|r| r.inserted == 0), "{again:?}");

    // The migrated user signs in with the old password; the OAuth user cannot.
    let (st, session) = app.login("owner@example.com", "old-password-1").await;
    assert_eq!(st, StatusCode::OK, "{session}");
    assert_eq!(session["user"]["id"], U1);
    assert_eq!(
        app.login("oauth@example.com", "").await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.login("oauth@example.com", "!").await.0,
        StatusCode::UNAUTHORIZED
    );

    let t = token(&session);
    assert_eq!(
        app.get("/api/state", &t).await.1["data"],
        json!({"nodes": [1, 2]})
    );
    let (_, totals) = app.get("/api/budget/account-totals", &t).await;
    let find = |id: &str| {
        totals
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["account_id"] == id)
            .unwrap()["total_cents"]
            .clone()
    };
    assert_eq!(find(CHECKING), -1500);
    assert_eq!(find(CARD), -1700);
    let (_, envs) = app.get("/api/envelopes", &t).await;
    assert_eq!(envs[0]["limit_cents"], 30000);
    let (_, pc) = app.get("/api/paycheck", &t).await;
    assert_eq!(pc["payee"], "Job");

    app.cleanup().await;
    source_guard.drop_db(source).await;
}

/// A user that is not copied (no email, or the email already has another id
/// here) must not abort the import: that user's rows are left out, the rest
/// is copied.
#[tokio::test]
async fn skips_the_rows_of_users_it_cannot_copy() {
    const ANON: &str = "33333333-3333-3333-3333-333333333333";
    const TAKEN: &str = "44444444-4444-4444-4444-444444444444";
    let (source, source_guard) = new_database(&superuser_url()).await;
    fake_supabase(&source).await;
    seed(&source).await;
    sqlx::raw_sql(&format!(
        "insert into auth.users (id, email, encrypted_password) values
           ('{ANON}', null, null),
           ('{TAKEN}', 'taken@example.com', null);
         insert into public.app_state (user_id, data) values
           ('{ANON}', '{{\"anon\": true}}'),
           ('{TAKEN}', '{{\"taken\": true}}');
         insert into public.accounts (user_id, name) values ('{ANON}', 'Anon');"
    ))
    .execute(&source)
    .await
    .unwrap();

    let app = spawn().await;
    // The email is already in use here, under another id.
    app.signup("taken@example.com", "password-1").await;

    let report = import_supabase(&source, &app.pool).await.unwrap();
    let row = |name| report.iter().find(|r| r.table == name).unwrap();
    assert_eq!((row("users").read, row("users").inserted), (3, 2));
    assert_eq!((row("accounts").read, row("accounts").inserted), (3, 2));
    assert_eq!((row("app_state").read, row("app_state").inserted), (3, 1));

    let (st, session) = app.login("owner@example.com", "old-password-1").await;
    assert_eq!(st, StatusCode::OK, "{session}");
    assert_eq!(
        app.get("/api/state", &token(&session)).await.1["data"],
        json!({"nodes": [1, 2]})
    );
    let (_, taken) = app.login("taken@example.com", "password-1").await;
    assert_eq!(
        app.get("/api/state", &token(&taken)).await.1["data"],
        serde_json::Value::Null
    );

    app.cleanup().await;
    source_guard.drop_db(source).await;
}
