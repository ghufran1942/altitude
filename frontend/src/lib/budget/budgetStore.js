import { request } from "../../api.js";

/* Budget lives in real tables, not the JSONB blob in store.js. Transaction
   volume would otherwise rewrite the entire app state on every keystroke.
   The two persistence models never touch — keep it that way.

   Every call goes to the backend, which limits it to the signed-in user.
   The userId parameters stay so this file mirrors localBudgetStore.js. */

const call = async (label, method, path, body) => {
  try {
    return await request(method, path, body);
  } catch (error) {
    console.error(`budget: ${label} failed`, error);
    throw new Error(error?.message || label);
  }
};

/* ---------------- accounts ---------------- */

export async function listAccounts(_userId) {
  return (await call("load accounts", "GET", "/accounts")) || [];
}

export async function createAccount(_userId, account) {
  return call("create account", "POST", "/accounts", account);
}

export async function updateAccount(id, patch) {
  return call("update account", "PATCH", `/accounts/${id}`, patch);
}

/* ---------------- envelopes ---------------- */

export async function listEnvelopes(_userId) {
  return (await call("load envelopes", "GET", "/envelopes")) || [];
}

export async function createEnvelope(_userId, envelope) {
  return call("create envelope", "POST", "/envelopes", envelope);
}

export async function updateEnvelope(id, patch) {
  return call("update envelope", "PATCH", `/envelopes/${id}`, patch);
}

/* ---------------- category groups ---------------- */

export async function listCategoryGroups(_userId) {
  return (await call("load category groups", "GET", "/category-groups")) || [];
}

export async function createCategoryGroup(_userId, group) {
  return call("create category group", "POST", "/category-groups", group);
}

export async function updateCategoryGroup(id, patch) {
  return call("update category group", "PATCH", `/category-groups/${id}`, patch);
}

/* ---------------- allocations ---------------- */

/** The amounts assigned to envelopes in one month. */
export async function listAllocations(_userId, month) {
  return (await call("load allocations", "GET", `/allocations?month=${encodeURIComponent(month)}`)) || [];
}

/* ---------------- transactions ---------------- */

/**
 * One month at a time. Loading every transaction would pull megabytes to
 * render a single screen — balances come from monthlyTotals() instead.
 */
export async function listMonth(_userId, month) {
  return (await call("load transactions", "GET", `/transactions?month=${encodeURIComponent(month)}`)) || [];
}

/** Every row that isn't a normal dated movement — starting balances. */
export async function listStarting(_userId) {
  return (await call("load starting balances", "GET", "/transactions?kind=starting")) || [];
}

/**
 * Compact per-envelope, per-month aggregate for balances and baselines.
 * Twenty envelopes over three years is ~720 rows regardless of volume.
 */
export async function monthlyTotals(_userId) {
  return (await call("load monthly totals", "GET", "/budget/monthly-totals")) || [];
}

/** Account balances as of now, computed server-side over all rows. */
export async function accountTotals(_userId) {
  return (await call("load account totals", "GET", "/budget/account-totals")) || [];
}

export async function createTransaction(_userId, tx) {
  return call("create transaction", "POST", "/transactions", tx);
}

export async function updateTransaction(id, patch) {
  return call("update transaction", "PATCH", `/transactions/${id}`, patch);
}

export async function deleteTransaction(id) {
  await call("delete transaction", "DELETE", `/transactions/${id}`);
}

/**
 * Bulk insert for CSV import, chunked so a large file doesn't exceed the
 * request limit. The backend skips rows whose import_hash already exists
 * rather than erroring, so a re-import is safe.
 */
export async function importTransactions(_userId, rows, chunkSize = 250) {
  let inserted = 0, skipped = 0;
  for (let i = 0; i < rows.length; i += chunkSize) {
    const res = await call("import transactions", "POST", "/transactions/import", {
      rows: rows.slice(i, i + chunkSize),
    });
    inserted += res.inserted;
    skipped += res.skipped;
  }
  return { inserted, skipped };
}

/**
 * Wipe one account's ledger, so a bad import can be redone from scratch.
 * Leaves rows on other accounts alone, including transfers that merely point
 * at this one — those belong to the account they were imported into.
 */
export async function deleteAccountTransactions(_userId, accountId) {
  const res = await call("clear account", "DELETE", `/accounts/${accountId}/transactions`);
  return res.deleted;
}

/**
 * Every row that moves one account on or before `date` — both ends of a
 * transfer included, since the receiving side only carries the account as
 * transfer_account_id. Used to work out the starting balance a CSV implies.
 */
export async function accountRowsThrough(_userId, accountId, date) {
  const q = `account_id=${encodeURIComponent(accountId)}&through=${encodeURIComponent(date)}`;
  return (await call("load account history", "GET", `/transactions?${q}`)) || [];
}

/** Hashes already present, so the import preview can flag duplicates. */
export async function existingHashes(_userId, hashes) {
  if (!hashes.length) return new Set();
  const found = new Set();
  for (let i = 0; i < hashes.length; i += 1000) {
    const res = await call("check duplicates", "POST", "/transactions/existing-hashes", {
      hashes: hashes.slice(i, i + 1000),
    });
    res.hashes.forEach((h) => found.add(h));
  }
  return found;
}

/* ---------------- paycheck ---------------- */

/** One recurring income stream per user, so this is a single row keyed on user_id. */
export async function getPaycheck(_userId) {
  return (await call("load paycheck", "GET", "/paycheck")) || null;
}

export async function savePaycheck(_userId, config) {
  return call("save paycheck", "PUT", "/paycheck", {
    payee: config.payee || "Paycheck",
    start_date: config.start_date || null,
    pay_days: config.pay_days || [],
    splits: config.splits || [],
  });
}

/* ---------------- first run ---------------- */

export const STARTER_ENVELOPES = [
  { name: "Rent", icon: "🏠" }, { name: "Groceries", icon: "🛒" },
  { name: "Gas", icon: "🚗" }, { name: "Eating out", icon: "🍜" },
  { name: "Utilities", icon: "⚡" }, { name: "Fun", icon: "🎬" },
];

export async function seedBudget(userId) {
  const account = await createAccount(userId, {
    name: "Checking", kind: "checking", on_budget: true, sort_order: 0,
  });
  const envelopes = [];
  for (let i = 0; i < STARTER_ENVELOPES.length; i++) {
    envelopes.push(await createEnvelope(userId, {
      ...STARTER_ENVELOPES[i], kind: "normal", sort_order: i,
    }));
  }
  return { account, envelopes };
}
