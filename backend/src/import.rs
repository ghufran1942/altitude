//! Data migration from a v1 Supabase project.
//!
//! `altitude-backend import-supabase --from <url>` connects to the Supabase
//! Postgres database (Project Settings → Database → connection string) and
//! copies every user and every row into this database:
//!
//! * `auth.users` → `users`. The id stays the same, so every foreign key
//!   stays valid. The bcrypt password hash is copied as it is: users sign in
//!   with their old password, and the backend re-hashes it with argon2id.
//!   A user with no password (for example an OAuth user) gets a hash that
//!   matches nothing: set a password with `create-user`.
//! * `public.app_state`, `accounts`, `envelopes`, `transactions`,
//!   `allocations`, `paychecks` → the tables with the same names.
//!
//! A user with no email, or whose email already belongs to another id in
//! the target, is not copied, and neither are that user's rows: the report
//! shows them as read but not inserted.
//!
//! The copy runs in one transaction on the target: it applies fully or not
//! at all. Rows whose primary key already exists are skipped, so running it
//! again is safe and copies only new rows. The source is only read.

use serde::Serialize;
use sqlx::PgPool;

use crate::auth::NO_PASSWORD;

/// One table: the query that reads it from Supabase as a JSON array, and the
/// columns to insert. Columns are matched by name with `jsonb_populate_recordset`,
/// so column order in the source does not matter.
struct Table {
    name: &'static str,
    source: &'static str,
    columns: &'static str,
}

/// In foreign-key order: parents first.
const TABLES: &[Table] = &[
    Table {
        name: "users",
        source: "select coalesce(json_agg(json_build_object(
                   'id', u.id,
                   'email', lower(u.email),
                   'password_hash', coalesce(nullif(u.encrypted_password, ''), $1),
                   'created_at', u.created_at,
                   'updated_at', coalesce(u.updated_at, u.created_at))), '[]')
                 from auth.users u where u.email is not null and u.email <> ''",
        columns: "id, email, password_hash, created_at, updated_at",
    },
    Table {
        name: "accounts",
        source: "select coalesce(json_agg(t), '[]') from public.accounts t",
        columns: "id, user_id, name, kind, on_budget, archived, sort_order, created_at",
    },
    Table {
        name: "envelopes",
        source: "select coalesce(json_agg(t), '[]') from public.envelopes t",
        columns: "id, user_id, name, icon, kind, linked_account_id, sort_order, archived, limit_cents, created_at",
    },
    Table {
        name: "transactions",
        source: "select coalesce(json_agg(t), '[]') from public.transactions t",
        columns: "id, user_id, account_id, date, amount_cents, payee, note, envelope_id, \
                  transfer_account_id, kind, cleared, import_hash, created_at",
    },
    Table {
        name: "allocations",
        source: "select coalesce(json_agg(t), '[]') from public.allocations t",
        columns: "id, user_id, month, envelope_id, amount_cents, created_at",
    },
    Table {
        name: "paychecks",
        source: "select coalesce(json_agg(t), '[]') from public.paychecks t",
        columns: "id, user_id, payee, start_date, pay_days, splits, created_at",
    },
    Table {
        name: "app_state",
        source: "select coalesce(json_agg(t), '[]') from public.app_state t",
        columns: "user_id, data, writer_id, updated_at",
    },
];

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct TableReport {
    pub table: &'static str,
    /// Rows read from Supabase.
    pub read: usize,
    /// Rows written. `read - inserted` rows already existed.
    pub inserted: u64,
}

/// Copy everything from `source` (Supabase) into `target` (v2).
pub async fn import_supabase(source: &PgPool, target: &PgPool) -> anyhow::Result<Vec<TableReport>> {
    // Read everything first, then write in one transaction.
    let mut data = Vec::with_capacity(TABLES.len());
    for t in TABLES {
        let mut q = sqlx::query_scalar::<_, serde_json::Value>(t.source);
        if t.name == "users" {
            q = q.bind(NO_PASSWORD);
        }
        let rows = q
            .fetch_one(source)
            .await
            .map_err(|e| anyhow::anyhow!("read {} from Supabase: {e}", t.name))?;
        data.push(rows);
    }

    let mut tx = target.begin().await?;
    let mut report = Vec::with_capacity(TABLES.len());
    for (t, rows) in TABLES.iter().zip(data) {
        let read = rows.as_array().map_or(0, Vec::len);
        // The target table's row type maps the JSON keys to typed columns.
        // A user can be left out: no email (anonymous or phone sign-in), or
        // the email already belongs to another id here. Rows of such a user
        // would break the foreign key and abort the whole copy, so only rows
        // of users that exist in the target are copied.
        let only_known_users = if t.name == "users" {
            ""
        } else {
            "where r.user_id in (select id from users)"
        };
        let sql = format!(
            "insert into {name} ({cols})
             select {cols} from jsonb_populate_recordset(null::{name}, $1::jsonb) r
             {only_known_users}
             on conflict do nothing",
            name = t.name,
            cols = t.columns,
        );
        let inserted = sqlx::query(&sql)
            .bind(rows)
            .execute(&mut *tx)
            .await
            .map_err(|e| anyhow::anyhow!("write {}: {e}", t.name))?
            .rows_affected();
        report.push(TableReport {
            table: t.name,
            read,
            inserted,
        });
    }
    tx.commit().await?;
    Ok(report)
}
