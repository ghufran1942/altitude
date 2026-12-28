import { beforeEach, describe, expect, it } from "vitest";
import { balanceDelta, startingAdjustment } from "./budget.js";
import * as local from "./localBudgetStore.js";

/* The rows of one account and their effect on its balance, with split parts
   that are transfers. The data is that of the server test of R-211. The local
   store has one user, so the "row of another user" case has no local form. */

const to = (account, cents) => ({ amount_cents: cents, transfer_account_id: account });
const food = (cents) => ({ amount_cents: cents, envelope_id: "e1" });

const tx = (extra) => ({ account_id: "x", date: "2026-03-10", amount_cents: -10000, ...extra });
const rows = {
  one: tx({ splits: [food(-7000), to("y", -3000)] }),
  two: tx({ splits: [to("y", -6000), to("y", -4000)] }),
  elsewhere: tx({ splits: [food(-7000), food(-3000)] }),
  whole: tx({ kind: "transfer", transfer_account_id: "y" }),
  onY: tx({ account_id: "y" }),
};

beforeEach(() => localStorage.clear());

describe("local store: the rows of one account through a date", () => {
  // R-212 (R-211, D-63, A110)
  it.each([
    ["y", "2026-03-10", ["one", "two", "whole", "onY"]],
    ["y", "2026-03-31", ["one", "two", "whole", "onY"]],
    ["y", "2026-03-09", []],
    ["x", "2026-03-10", ["one", "two", "elsewhere", "whole"]],
    ["z", "2026-03-10", []],
  ])("of %s through %s are %j, each once with all its parts", async (account, day, names) => {
    const made = {};
    for (const [name, row] of Object.entries(rows)) made[name] = await local.createTransaction("u", row);

    const byId = (list) => [...list].sort((a, b) => a.id.localeCompare(b.id));
    const found = await local.accountRowsThrough("u", account, day);
    expect(byId(found)).toEqual(byId(names.map((n) => made[n])));
  });
});

// t1 of R-126
const t1 = tx({ kind: "normal", splits: [food(-7000), to("y", -3000)] });
const whole = { account_id: "x", amount_cents: -10000, kind: "transfer", transfer_account_id: "y" };
const plain = { account_id: "x", amount_cents: -500, kind: "normal", transfer_account_id: null };

// [case, row, delta of x, of y, of z]
const deltas = [
  ["a transfer part, on its account too", t1, -10000, 3000, 0],
  ["two parts to one account", { ...t1, splits: rows.two.splits }, -10000, 10000, 0],
  ["a part that is a transfer to the row's own account",
    { ...t1, splits: [food(-7000), to("x", -3000)] }, -7000, 0, 0],
  ["parts without a transfer", { ...t1, splits: rows.elsewhere.splits }, -10000, 0, 0],
  ["a whole transfer without the key splits", whole, -10000, 10000, 0],
  ["a whole transfer with splits []", { ...whole, splits: [] }, -10000, 10000, 0],
  ["a plain row without the key splits", plain, -500, 0, 0],
  ["a plain row with splits []", { ...plain, splits: [] }, -500, 0, 0],
];

describe("balanceDelta with split parts", () => {
  // R-212 (D-63, A110)
  it.each(deltas)("counts %s", (_case, row, x, y, z) => {
    expect(["x", "y", "z"].map((account) => balanceDelta(account, row))).toEqual([x, y, z]);
  });
});

describe("starting balance with split parts", () => {
  const onY = tx({ account_id: "y", amount_cents: -500, kind: "normal" });

  // R-212 (A110)
  it("subtracts a transfer part to the account from the balance of the file", () => {
    expect(startingAdjustment("y", 10000, [t1, onY])).toBe(7500);
  });

  // R-212 (ST-37): the same through the rows of the local store.
  it("gives the same from the rows of the local store", async () => {
    await local.createTransaction("u", t1);
    await local.createTransaction("u", onY);

    const through = await local.accountRowsThrough("u", "y", "2026-03-10");
    expect(startingAdjustment("y", 10000, through)).toBe(7500);
  });
});
