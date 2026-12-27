import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { request } from "../../api.js";
import * as cloud from "./budgetStore.js";

/* The cloud store runs against a mocked `request`, the local store against
   jsdom's localStorage. */
vi.mock("../../api.js", () => ({ request: vi.fn() }));

const T1 = "2026-01-01T00:00:00.000Z";
const T2 = "2026-01-02T00:00:00.000Z";

let local;

/** Set the clock that stamps `created_at`. */
const at = (instant) => vi.setSystemTime(new Date(instant));

/** The method, path and body of each call to `request`. */
const sent = () => request.mock.calls.map(([method, path, body]) => [method, path, body]);

beforeEach(async () => {
  localStorage.clear();
  request.mockReset();
  vi.useFakeTimers({ toFake: ["Date"] });
  at(T1);
  // A fresh module per test: no state carries over in memory.
  vi.resetModules();
  local = await import("./localBudgetStore.js");
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("cloud store: category groups", () => {
  // R-131
  it("lists, creates and updates groups with the API methods, paths and bodies", async () => {
    const row = { id: "g1", name: "Bills", sort_order: 0, archived: false, created_at: T1 };
    request.mockResolvedValueOnce([row]).mockResolvedValueOnce(row)
      .mockResolvedValueOnce({ ...row, archived: true });

    expect(await cloud.listCategoryGroups("u")).toEqual([row]);
    expect(await cloud.createCategoryGroup("u", { name: "Bills" })).toEqual(row);
    expect(await cloud.updateCategoryGroup("g1", { archived: true })).toEqual({ ...row, archived: true });

    expect(sent()).toEqual([
      ["GET", "/category-groups", undefined],
      ["POST", "/category-groups", { name: "Bills" }],
      ["PATCH", "/category-groups/g1", { archived: true }],
    ]);
  });

  // R-131, Defaults (error and message text)
  it("throws the server text when a group request fails", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    request.mockRejectedValue(new Error("not found"));

    await expect(cloud.listCategoryGroups("u")).rejects.toThrow(/^not found$/);
    await expect(cloud.createCategoryGroup("u", { name: "x" })).rejects.toThrow(/^not found$/);
    await expect(cloud.updateCategoryGroup("g9", { name: "x" })).rejects.toThrow(/^not found$/);
  });
});

describe("local store: category groups", () => {
  // R-132 (R-116)
  it("creates a group with sort_order 0 and archived false by default, and stores it", async () => {
    const row = await local.createCategoryGroup("u", { name: "Bills" });

    expect(row).toMatchObject({ name: "Bills", sort_order: 0, archived: false, created_at: T1 });
    expect(row.id).toEqual(expect.any(String));
    expect(await local.listCategoryGroups("u")).toEqual([row]);

    const given = await local.createCategoryGroup("u", { name: "Old", sort_order: 3, archived: true });
    expect(given).toMatchObject({ name: "Old", sort_order: 3, archived: true });
    expect(given.id).not.toBe(row.id);
  });

  // R-132 (R-115)
  it("lists groups by sort_order, then created_at", async () => {
    await local.createCategoryGroup("u", { name: "last", sort_order: 2 });
    at(T2);
    await local.createCategoryGroup("u", { name: "second", sort_order: 0 });
    at(T1);
    await local.createCategoryGroup("u", { name: "first", sort_order: 0 });

    const names = (await local.listCategoryGroups("u")).map((g) => g.name);
    expect(names).toEqual(["first", "second", "last"]);
  });

  // R-132 (R-117)
  it("changes only the given fields of a group", async () => {
    const row = await local.createCategoryGroup("u", { name: "Bills", sort_order: 1 });
    at(T2);

    const updated = await local.updateCategoryGroup(row.id, { archived: true });

    expect(updated).toEqual({ ...row, archived: true });
    expect(await local.listCategoryGroups("u")).toEqual([updated]);
  });

  // R-132 (R-117)
  it("refuses to update an unknown group and changes nothing", async () => {
    const row = await local.createCategoryGroup("u", { name: "Bills" });

    await expect(local.updateCategoryGroup("nope", { name: "x" })).rejects.toThrow(/^[A-Z][a-z ]* not found\.$/);
    expect(await local.listCategoryGroups("u")).toEqual([row]);
  });

  // R-132: cleared data holds no groups, also in the same module instance.
  it("gives no groups after the stored data is cleared", async () => {
    await local.createCategoryGroup("u", { name: "Bills" });
    await local.clearLocalBudget();

    expect(await local.listCategoryGroups("u")).toEqual([]);
  });

  // R-132 (E1): data saved before groups existed has no key for them.
  it("loads data saved without groups and accepts a first group", async () => {
    await local.createEnvelope("u", { name: "Rent" });
    const key = localStorage.key(0);
    const { accounts, envelopes, transactions, paycheck } = JSON.parse(localStorage.getItem(key));
    localStorage.setItem(key, JSON.stringify({ accounts, envelopes, transactions, paycheck }));

    expect(await local.listCategoryGroups("u")).toEqual([]);
    const row = await local.createCategoryGroup("u", { name: "Bills" });
    expect(await local.listCategoryGroups("u")).toEqual([row]);
    expect((await local.listEnvelopes("u")).map((e) => e.name)).toEqual(["Rent"]);
  });
});

describe("local store: envelope group_id", () => {
  // R-132 (R-118)
  it("is null by default and is stored when given", async () => {
    const group = await local.createCategoryGroup("u", { name: "Bills" });
    const plain = await local.createEnvelope("u", { name: "Fun" });
    at(T2);
    const grouped = await local.createEnvelope("u", { name: "Rent", group_id: group.id });

    expect(plain.group_id).toBeNull();
    expect(grouped.group_id).toBe(group.id);
    expect((await local.listEnvelopes("u")).map((e) => e.group_id)).toEqual([null, group.id]);
  });

  // R-132 (R-118)
  it("is kept by a patch without it and cleared by null", async () => {
    const group = await local.createCategoryGroup("u", { name: "Bills" });
    const row = await local.createEnvelope("u", { name: "Rent" });
    const stored = async () => (await local.listEnvelopes("u"))[0].group_id;

    await local.updateEnvelope(row.id, { group_id: group.id });
    expect(await stored()).toBe(group.id);
    await local.updateEnvelope(row.id, { name: "x" });
    expect(await stored()).toBe(group.id);
    await local.updateEnvelope(row.id, { group_id: null });
    expect(await stored()).toBeNull();
  });

  // R-132 (R-118)
  it("is null on the sample envelopes", async () => {
    await local.seedSampleBudget("u");

    expect((await local.listEnvelopes("u")).map((e) => e.group_id)).toEqual(Array(6).fill(null));
  });
});

describe("cloud store: allocations", () => {
  // R-131
  it("gets the rows of one month, with the month encoded in the query", async () => {
    const rows = [{ envelope_id: "e1", month: "2026-01", amount_cents: 2500 }];
    request.mockResolvedValueOnce(rows).mockResolvedValueOnce([]);

    expect(await cloud.listAllocations("u", "2026-01")).toEqual(rows);
    expect(await cloud.listAllocations("u", "2026-02&x=1")).toEqual([]);

    expect(sent()).toEqual([
      ["GET", "/allocations?month=2026-01", undefined],
      ["GET", "/allocations?month=2026-02%26x%3D1", undefined],
    ]);
  });

  // R-131, Defaults (error and message text)
  it("throws the server text when the request fails", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    request.mockRejectedValue(new Error("month must be YYYY-MM"));

    await expect(cloud.listAllocations("u", "x")).rejects.toThrow(/^month must be YYYY-MM$/);
  });
});

describe("local store: allocations", () => {
  // R-134
  it("returns no rows for any month and sends no request", async () => {
    await local.createEnvelope("u", { name: "Rent" });

    for (const month of ["2026-01", "1999-12", "x", ""]) {
      expect(await local.listAllocations("u", month)).toEqual([]);
    }
    expect(sent()).toEqual([]);
  });
});

/* ---------------- split parts ---------------- */

const part = (amount_cents, extra) => ({ amount_cents, ...extra });
const halves = () => [
  part(-6000, { envelope_id: "e1", payee: "Market", note: "food" }),
  part(-4000, { transfer_account_id: "y", payee: "Bank", note: "card" }),
];
const parent = (extra) => ({ account_id: "x", date: "2026-01-05", amount_cents: -10000, ...extra });
const month = () => local.listMonth("u", "2026-01");
/** The parts by amount, without the order the store gives them. */
const byAmount = (row) => [...row.splits].sort((a, b) => a.amount_cents - b.amount_cents);
const none = { envelope_id: null, transfer_account_id: null, payee: null, note: null };
const stored = [
  { ...none, amount_cents: -6000, envelope_id: "e1", payee: "Market", note: "food" },
  { ...none, amount_cents: -4000, transfer_account_id: "y", payee: "Bank", note: "card" },
];

const COUNT = "a split needs 2 to 100 parts";
const SUM = "split amounts must add up to amount_cents";
const ENVELOPE = "a split transaction cannot have an envelope";
const TRANSFER = "a split transaction cannot be a transfer";
const KIND = "a split transaction must be kind normal";
// [case, parts, parent fields, text]
const refused = [
  ["1 part", [part(-10000)], {}, COUNT],
  ["101 parts", [part(-9900), ...Array(100).fill(part(-1))], {}, COUNT],
  ["sum -9999", [part(-6000), part(-3999)], {}, SUM],
  ["an envelope", halves(), { envelope_id: "e1" }, ENVELOPE],
  ["a transfer account", halves(), { transfer_account_id: "y" }, TRANSFER],
  ["kind starting", halves(), { kind: "starting" }, KIND],
  ["wrong sum and envelope", [part(-1), part(-1)], { envelope_id: "e1" }, SUM],
  ["envelope and transfer", halves(), { envelope_id: "e1", transfer_account_id: "y", kind: "transfer" }, ENVELOPE],
  ["transfer account and kind", halves(), { transfer_account_id: "y", kind: "transfer" }, TRANSFER],
];

describe("cloud store: split parts", () => {
  // R-131
  it("passes splits through create and update", async () => {
    const body = parent({ splits: halves() });
    await cloud.createTransaction("u", body);
    await cloud.updateTransaction("t1", { splits: [] });

    expect(sent()).toEqual([["POST", "/transactions", body], ["PATCH", "/transactions/t1", { splits: [] }]]);
  });
});

describe("local store: split parts", () => {
  // R-133 (D-15, D-24)
  it("stores the parts on the transaction, each with its own id, apart from the caller's array", async () => {
    const splits = halves();
    const row = await local.createTransaction("u", parent({ splits }));
    expect(splits).toEqual(halves());
    splits[0].amount_cents = -1;
    splits.pop();

    expect(byAmount(row)).toMatchObject(stored);
    expect(await month()).toEqual([row]);
    const ids = row.splits.map((p) => p.id);
    expect(ids).toEqual([expect.any(String), expect.any(String)]);
    expect(new Set(ids).size).toBe(2);
  });

  // R-133 (R-122): 100 parts is the upper bound.
  it("accepts 100 parts", async () => {
    const row = await local.createTransaction("u", parent({ amount_cents: -100, splits: Array(100).fill(part(-1)) }));

    expect(new Set(row.splits.map((p) => p.id)).size).toBe(100);
  });

  // R-133 (R-122, D-15 texts and their order)
  it.each(refused)("refuses a create with %s and stores nothing", async (_case, splits, extra, text) => {
    await expect(local.createTransaction("u", parent({ ...extra, splits }))).rejects.toThrow(new RegExp(`^${text}$`));
    expect(await month()).toEqual([]);
  });

  // R-133 (R-122, D-15): the update is checked on the resulting row.
  it.each(refused)("refuses an update with %s and changes nothing", async (_case, splits, extra, text) => {
    const row = await local.createTransaction("u", parent(extra));
    const before = await month();

    await expect(local.updateTransaction(row.id, { splits })).rejects.toThrow(new RegExp(`^${text}$`));
    expect(await month()).toEqual(before);
  });

  // R-133 (D-15): fields in the same patch are part of the resulting row.
  it("checks new parts against the amount and envelope of the same update", async () => {
    const row = await local.createTransaction("u", parent({ envelope_id: "e1" }));
    const splits = halves();
    const updated = await local.updateTransaction(row.id, { envelope_id: null, splits });
    splits[0].amount_cents = -1;
    expect(byAmount(updated)).toMatchObject(stored);

    await expect(local.updateTransaction(row.id, { amount_cents: -9000, splits: halves() }))
      .rejects.toThrow(new RegExp(`^${SUM}$`));
    const next = [part(-5000), part(-4000)];
    await local.updateTransaction(row.id, { amount_cents: -9000, splits: next });
    expect(byAmount((await month())[0]).map((p) => p.amount_cents)).toEqual([-5000, -4000]);
  });

  // R-133 (R-123)
  it("replaces all parts with new ones, and keeps them when splits is absent", async () => {
    const row = await local.createTransaction("u", parent({ splits: halves() }));
    const old = row.splits.map((p) => p.id);
    await local.updateTransaction(row.id, { note: "n" });
    expect((await month())[0].splits).toEqual(row.splits);

    await local.updateTransaction(row.id, { splits: [part(-5000), part(-3000), part(-2000)] });
    const [{ splits }] = await month();
    expect(splits.map((p) => p.amount_cents).sort()).toEqual([-2000, -3000, -5000]);
    expect(splits.filter((p) => old.includes(p.id))).toEqual([]);
  });

  // R-133 (R-123, R-195, A87)
  it.each([[[]], [null]])("treats splits %j as not split, on create and on update", async (empty) => {
    const made = await local.createTransaction("u", parent({ envelope_id: "e1", splits: empty }));
    expect(await month()).toEqual([{ ...made, envelope_id: "e1", splits: [] }]);

    await local.updateTransaction(made.id, { envelope_id: null, splits: halves() });
    await local.updateTransaction(made.id, { envelope_id: "e2", splits: empty });
    expect(await month()).toEqual([{ ...made, envelope_id: "e2", splits: [] }]);
  });

  // R-133 (D-15): every row carries splits.
  it("gives splits [] on rows made or imported without it", async () => {
    await local.createTransaction("u", parent({ kind: "starting" }));
    await local.importTransactions("u", [parent()]);

    expect((await month()).map((t) => t.splits)).toEqual([[], []]);
    expect((await local.listStarting("u")).map((t) => t.splits)).toEqual([[]]);
  });
});

/** Edit the stored transactions directly, for data the store itself cannot make. */
const editSaved = (edit) => {
  const key = localStorage.key(0);
  const db = JSON.parse(localStorage.getItem(key));
  db.transactions.forEach(edit);
  localStorage.setItem(key, JSON.stringify(db));
};

describe("local store: split parts as saved", () => {
  // R-133 (D-15)
  it("gives parts new ids and positions, in input order, ignoring the caller's", async () => {
    const amounts = [-3000, -5000, -2000];
    const splits = amounts.map((a, i) => part(a, { id: "mine", sort_order: 9 - i }));
    const saved = amounts.map((a, i) => ({ ...none, id: expect.any(String), amount_cents: a, sort_order: i }));

    const row = await local.createTransaction("u", parent({ splits }));
    expect(row.splits).toEqual(saved);
    expect((await month())[0].splits).toEqual(row.splits);
    const updated = await local.updateTransaction(row.id, { splits });
    expect(updated.splits).toEqual(saved);
    const ids = [...row.splits, ...updated.splits].map((p) => p.id);
    expect(new Set([...ids, "mine"]).size).toBe(7);
  });

  // R-133 (D-15): data saved before split parts has no `splits` key.
  it("lists a row saved without splits as not split", async () => {
    await local.createTransaction("u", parent({ kind: "starting" }));
    editSaved((t) => delete t.splits);

    expect((await month()).map((t) => t.splits)).toEqual([[]]);
    expect((await local.listStarting("u")).map((t) => t.splits)).toEqual([[]]);
  });

  // R-125
  it("stores an imported row that carries splits with none", async () => {
    await local.importTransactions("u", [parent({ splits: halves() })]);

    expect((await month()).map((t) => t.splits)).toEqual([[]]);
  });
});

/* ---------------- updates that keep the parts ---------------- */

// [case, patch, text]
const refusedKept = [
  ["amount -1", { amount_cents: -1 }, SUM],
  ["an envelope", { envelope_id: "e1" }, ENVELOPE],
  ["a transfer account", { transfer_account_id: "y" }, TRANSFER],
  ["kind transfer", { kind: "transfer" }, KIND],
  ["amount and envelope", { amount_cents: -1, envelope_id: "e1" }, SUM],
  ["envelope and transfer account", { envelope_id: "e1", transfer_account_id: "y", kind: "transfer" }, ENVELOPE],
  ["transfer account and kind", { transfer_account_id: "y", kind: "transfer" }, TRANSFER],
];

describe("local store: updates that keep split parts", () => {
  // R-198 (R-196, D-15, A86)
  it.each(refusedKept)("refuses %s on a split row and changes nothing", async (_case, patch, text) => {
    const row = await local.createTransaction("u", parent({ splits: halves() }));
    const before = await month();

    await expect(local.updateTransaction(row.id, patch)).rejects.toThrow(new RegExp(`^${text}$`));
    expect(await month()).toEqual(before);
  });

  // R-198 (R-196)
  it.each([[{ note: "x" }], [{ amount_cents: -10000, envelope_id: null }]])("stores %j on a split row", async (patch) => {
    const row = await local.createTransaction("u", parent({ splits: halves() }));
    const expected = { ...row, ...patch };

    expect(await local.updateTransaction(row.id, patch)).toEqual(expected);
    expect(await month()).toEqual([expected]);
  });

  // R-198 (R-196): the same bodies on a row without parts.
  it.each(refusedKept.slice(0, 4))("stores %s on a row without parts", async (_case, patch) => {
    const row = await local.createTransaction("u", parent());

    await local.updateTransaction(row.id, patch);
    expect(await month()).toEqual([{ ...row, ...patch }]);
  });

  // R-198 (R-196): only the four fields start the check, also when the parts no longer add up.
  it("checks a row whose parts do not add up only when one of the four fields is set", async () => {
    const row = await local.createTransaction("u", parent({ splits: [part(-7000), part(-2000), part(-1000)] }));
    editSaved((t) => t.splits.pop());

    await local.updateTransaction(row.id, { note: "x" });
    await expect(local.updateTransaction(row.id, { amount_cents: -10000 })).rejects.toThrow(new RegExp(`^${SUM}$`));
    expect(await month()).toEqual([{ ...row, note: "x", splits: row.splits.slice(0, 2) }]);
  });
});

/* ---------------- totals of split parts ---------------- */

const plain = (extra) => parent({ amount_cents: -500, envelope_id: "e1", ...extra });
const split = (parts, extra) => parent({ splits: parts.map(([cents, e]) => part(cents, e)), ...extra });
const E1 = { envelope_id: "e1" };
const E2 = { envelope_id: "e2" };
const toY = { transfer_account_id: "y" };
/** `[envelope, month, cents]` rows of monthlyTotals, in a fixed order. */
const monthly = async () => (await local.monthlyTotals("u"))
  .map((r) => [r.envelope_id, r.month, r.total_cents]).sort((a, b) => String(a).localeCompare(String(b)));
const balances = async () =>
  Object.fromEntries((await local.accountTotals("u")).map((r) => [r.account_id, r.total_cents]));

// [case, rows to create, edit of the saved rows, monthly totals, account totals]
const totals = [
  ["parts by envelope, added to plain rows (R-010)",
    [split([[-6000, E1], [-4000, E2]], { date: "2026-03-10" }), plain({ date: "2026-03-11" })], null,
    [["e1", "2026-03", -6500], ["e2", "2026-03", -4000]], { x: -10500 }],
  ["a transfer part, on the other account only (R-011, R-013)",
    [split([[-7000, E1], [-3000, toY]])], null,
    [["e1", "2026-01", -7000]], { x: -10000, y: 3000 }],
  ["a part without an envelope",
    [split([[-6000, E1], [-4000, {}]])], null,
    [[null, "2026-01", -4000], ["e1", "2026-01", -6000]], { x: -10000 }],
  ["a split parent saved with an envelope, not counted twice",
    [split([[-6000, E1], [-4000, E2]])], (t) => { t.envelope_id = "e9"; },
    [["e1", "2026-01", -6000], ["e2", "2026-01", -4000]], { x: -10000 }],
  ["parts of a parent that is not normal (R-011, R-013)",
    [split([[-7000, E1], [-3000, toY]])], (t) => { t.kind = "starting"; },
    [], { x: -10000, y: 3000 }],
  ["parts that no longer add up, with the parent amount on its account (R-013)",
    [split([[-6000, E1], [-3000, E2], [-1000, toY]])], (t) => { t.splits.pop(); },
    [["e1", "2026-01", -6000], ["e2", "2026-01", -3000]], { x: -10000 }],
  ["rows without parts, as before",
    [plain(), plain({ amount_cents: -200, envelope_id: null }),
      plain({ amount_cents: 5000, envelope_id: null, kind: "starting" }),
      plain({ amount_cents: -300, envelope_id: null, kind: "transfer", ...toY })], null,
    [[null, "2026-01", -200], ["e1", "2026-01", -500]], { x: 4000, y: 300 }],
];

describe("local store: totals of split parts", () => {
  // R-133 (R-010, R-011, R-013, D-14)
  it.each(totals)("counts %s", async (_case, rows, edit, byEnvelope, byAccount) => {
    for (const row of rows) await local.createTransaction("u", row);
    if (edit) editSaved(edit);

    expect(await monthly()).toEqual(byEnvelope);
    expect(await balances()).toEqual(byAccount);
  });
});
