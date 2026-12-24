//! Architecture tests for the YNAB sync (ST-02, ST-09, ST-11, ST-12, ST-26).
//!
//! Each rule scans source text. A listed file that does not exist yet passes.

use std::fs;
use std::path::{Path, PathBuf};

const PURE: &[&str] = &[
    "src/ynab/wire.rs",
    "src/ynab/model.rs",
    "src/ynab/money.rs",
    "src/ynab/map.rs",
    "src/ynab/map_accounts.rs",
    "src/ynab/map_categories.rs",
    "src/ynab/map_months.rs",
    "src/ynab/map_transactions.rs",
];

/// ST-11: no I/O, clock, environment or randomness.
const PURE_IO: &[&str] = &[
    "sqlx",
    "reqwest",
    "tokio",
    "axum",
    "std::fs",
    "std::env",
    "std::net",
    "std::time",
    "Utc::now",
    "Local::now",
    "rand",
    "new_v4",
    "tracing",
];

/// ST-12: no global or interior mutability.
const PURE_STATE: &[&str] = &[
    "static mut",
    "thread_local!",
    "Cell<",
    "RefCell<",
    "Mutex<",
    "RwLock<",
    "OnceLock<",
    "OnceCell<",
];

/// ST-09: wire types read milliunits only.
const WIRE_BANNED: &[&str] = &["_currency", "_formatted", "f32", "f64"];

/// ST-26: apply files hold no pool and no transaction control.
const APPLY_BANNED: &[&str] = &["PgPool", ".begin(", ".commit("];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn violations(path: &Path, banned: &[&str]) -> Vec<String> {
    let text = read(path);
    banned
        .iter()
        .filter(|word| text.contains(**word))
        .map(|word| format!("{} contains `{word}`", path.display()))
        .collect()
}

fn assert_clean(found: Vec<String>) {
    assert!(found.is_empty(), "violations:\n{}", found.join("\n"));
}

#[test]
fn pure_modules_have_no_io_and_no_shared_state() {
    let found: Vec<String> = PURE
        .iter()
        .map(|rel| root().join(rel))
        .filter(|path| path.exists())
        .flat_map(|path| [violations(&path, PURE_IO), violations(&path, PURE_STATE)].concat())
        .collect();
    assert_clean(found);
}

#[test]
fn wire_types_read_only_milliunits() {
    let path = root().join("src/ynab/wire.rs");
    if path.exists() {
        assert_clean(violations(&path, WIRE_BANNED));
    }
}

#[test]
fn apply_files_hold_no_pool_and_no_transaction_control() {
    let mut files = Vec::new();
    files_under(&root().join("src/ynab"), &mut files);
    let found: Vec<String> = files
        .iter()
        .filter(|path| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.starts_with("apply") && name.ends_with(".rs")
        })
        .flat_map(|path| violations(path, APPLY_BANNED))
        .collect();
    assert_clean(found);
}

#[test]
fn ynab_base_url_is_in_one_source_file_and_no_test_file() {
    let host = "api.ynab.com";
    let mut src = Vec::new();
    files_under(&root().join("src"), &mut src);
    let in_src: Vec<_> = src
        .iter()
        .filter(|p| read(p).contains(host))
        .map(|p| p.display().to_string())
        .collect();
    assert!(
        in_src.len() <= 1,
        "YNAB base URL in more than one src file: {in_src:?}"
    );

    let mut tests = Vec::new();
    files_under(&root().join("tests"), &mut tests);
    let in_tests: Vec<_> = tests
        .iter()
        .filter(|p| p.file_name().and_then(|n| n.to_str()) != Some("arch.rs"))
        .filter(|p| {
            fs::read(p)
                .map(|bytes| String::from_utf8_lossy(&bytes).contains(host))
                .unwrap_or(false)
        })
        .map(|p| p.display().to_string())
        .collect();
    assert!(
        in_tests.is_empty(),
        "YNAB base URL in test files: {in_tests:?}"
    );
}
