import { describe, expect, it } from "vitest";
import { barReference, indexAllocations } from "./allocations.js";

// R-130, Q7
describe("indexAllocations", () => {
  const row = (envelope_id, amount_cents) => ({ envelope_id, month: "2026-01", amount_cents });

  it.each([
    ["maps each envelope_id to its amount_cents",
      [row("e1", 5000), row("e2", 3000)], [["e1", 5000], ["e2", 3000]]],
    ["keeps amounts of 0 and below as they are",
      [row("e1", 0), row("e2", -250)], [["e1", 0], ["e2", -250]]],
    ["returns an empty Map for no rows", [], []],
  ])("%s", (_name, rows, entries) => {
    const input = structuredClone(rows);
    input.forEach(Object.freeze);
    Object.freeze(input);
    const map = indexAllocations(input);
    expect(map).toBeInstanceOf(Map);
    expect(map.size).toBe(entries.length);
    expect(map).toEqual(new Map(entries));
    expect(input).toEqual(rows);
  });
});

// R-129, D-21, Q7
describe("barReference", () => {
  const args = (limitCents, allocationCents, baselineCents) =>
    ({ limitCents, allocationCents, baselineCents });
  const limit = (cents) => ({ cents, source: "limit" });
  const assigned = (cents) => ({ cents, source: "assigned" });
  const avg = (cents) => ({ cents, source: "avg" });

  it.each([
    ["prefers the limit", args(5000, 3000, 2000), limit(5000)],
    ["prefers a smaller limit over larger values", args(100, 3000, 2000), limit(100)],
    ["uses the allocation without a limit", args(null, 3000, 2000), assigned(3000)],
    ["uses the baseline without the others", args(null, null, 2000), avg(2000)],
    ["treats a limit of 0 as a value", args(0, 3000, 2000), limit(0)],
    ["treats an allocation of 0 as a value", args(null, 0, 2000), assigned(0)],
    ["treats a baseline of 0 as a value", args(null, null, 0), avg(0)],
    ["keeps a negative limit", args(-100, 3000, 2000), limit(-100)],
    ["keeps a negative allocation", args(null, -100, 2000), assigned(-100)],
    ["keeps a negative baseline", args(null, null, -100), avg(-100)],
    ["treats undefined as absent", args(undefined, undefined, 2000), avg(2000)],
    ["treats omitted fields as absent", { allocationCents: 3000 }, assigned(3000)],
    ["returns null when all are null", args(null, null, null), null],
    ["returns null when all are omitted", {}, null],
  ])("%s", (_name, input, expected) => {
    const frozen = Object.freeze({ ...input });
    expect(barReference(frozen)).toStrictEqual(expected);
    expect(frozen).toEqual(input);
  });
});
