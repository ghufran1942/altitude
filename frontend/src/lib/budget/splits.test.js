import { describe, expect, it } from "vitest";
import { expandSplits, splitError } from "./splits.js";

/** Freeze all the way down, so a write to an input throws. */
const freeze = (v) => {
  if (v && typeof v === "object") Object.values(v).forEach(freeze);
  return Object.freeze(v);
};

const part = (id, amount_cents, envelope_id = null, transfer_account_id = null) =>
  ({ id, amount_cents, envelope_id, transfer_account_id });

const row = (id, over) => ({
  id, account_id: "X", date: "2026-03-10", payee: "Market", amount_cents: -10000,
  envelope_id: null, transfer_account_id: null, kind: "normal", ...over,
});

const partRow = (id, amount_cents, envelope_id, transfer_account_id, kind) => ({
  id, account_id: "X", date: "2026-03-10", payee: "Market",
  amount_cents, envelope_id, transfer_account_id, kind,
});

// R-126, D-14
describe("expandSplits", () => {
  const t1 = row("t1", { splits: [part("s1", -7000, "E1"), part("s2", -3000, null, "Y")] });
  const t2 = row("t2", { amount_cents: -500, envelope_id: "E2", splits: [] });
  const t3 = row("t3", { amount_cents: -300, kind: "transfer", transfer_account_id: "Y" });

  it("replaces a split row by its parts in place and passes other rows unchanged", () => {
    const input = freeze(structuredClone([t1, t2, t3]));
    const out = expandSplits(input);
    expect(out).toHaveLength(4);
    expect(out[0]).toMatchObject(partRow("s1", -7000, "E1", null, "normal"));
    expect(out[1]).toMatchObject(partRow("s2", -3000, null, "Y", "transfer"));
    expect(out.slice(2)).toEqual([t2, t3]);
    expect(input).toEqual([t1, t2, t3]);
  });

  it("gives a part without transfer_account_id the parent kind", () => {
    const parent = row("t4", { kind: "starting", splits: [part("a", -4000, "E1"), part("b", -6000)] });
    const out = expandSplits([parent]);
    expect(out).toHaveLength(2);
    expect(out[0]).toMatchObject(partRow("a", -4000, "E1", null, "starting"));
    expect(out[1]).toMatchObject(partRow("b", -6000, null, null, "starting"));
  });

  it("returns [] for no rows", () => {
    expect(expandSplits(freeze([]))).toEqual([]);
  });
});

// R-127, R-122, D-15
describe("splitError", () => {
  const COUNT = "a split needs 2 to 100 parts";
  const SUM = "split amounts must add up to amount_cents";
  const parts = (...cents) => cents.map((c, i) => part(`p${i}`, c, "E1"));
  const ones = (n) => parts(...Array(n).fill(-1));

  it.each([
    ["two parts", -10000, parts(-6000, -4000), null],
    ["a transfer part", -10000, [part("a", -7000, "E1"), part("b", -3000, null, "Y")], null],
    ["mixed signs", -1000, parts(-1200, 200), null],
    ["a zero total", 0, parts(500, -500), null],
    ["100 parts", -100, ones(100), null],
    ["no parts", 0, [], COUNT],
    ["one part", -10000, parts(-10000), COUNT],
    ["101 parts", -101, ones(101), COUNT],
    ["no parts and a sum that differs", -10000, [], COUNT],
    ["one part and a sum that differs", -10000, parts(-6000), COUNT],
    ["101 parts and a sum that differs", -10000, ones(101), COUNT],
    ["a sum one cent short", -10000, parts(-6000, -3999), SUM],
    ["a sum one cent over", -10000, parts(-6000, -4001), SUM],
    ["a sum of the opposite sign", -10000, parts(6000, 4000), SUM],
  ])("%s", (_name, amountCents, splits, expected) => {
    const input = freeze(structuredClone(splits));
    expect(splitError(amountCents, input)).toBe(expected);
    expect(input).toEqual(splits);
  });
});
