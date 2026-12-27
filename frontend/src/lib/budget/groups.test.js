import { describe, expect, it } from "vitest";
import { groupEnvelopeRows } from "./groups.js";

/** Freeze all the way down, so a write to an input throws. */
const freeze = (v) => {
  if (v && typeof v === "object") Object.values(v).forEach(freeze);
  return Object.freeze(v);
};

const row = (id, group_id, spent = 100) => ({ envelope: { id, name: id, group_id }, spent });
const unassigned = { envelope: { id: "__unassigned", name: "Unassigned", icon: "❓" }, spent: 900 };
const group = (id, name, sort_order, created_at = "2026-01-01T00:00:00Z") =>
  ({ id, user_id: "u", name, sort_order, archived: false, created_at });

const g1 = group("g1", "Bills", 1);
const g2 = group("g2", "Fun", 0);

/** Output entry: a `{id, name}` heading (or null) over the given input rows. */
const under = (g, ...rows) => ({ group: g && { id: g.id, name: g.name }, rows });

const e1 = row("e1", "g2");
const e2 = row("e2", "g1");
const e3 = row("e3", null);
const e4 = row("e4", "gx");

// Rows of one group, in an order that neither id nor spent would produce.
const a = row("b", "g1", 50);
const b = row("c", "g1", 70);
const c = row("a", "g1", 60);
const x = row("z", null, 1);
const y = row("y", "gx", 2);

// Equal sort_order: created_at decides.
const older = group("n", "Zed", 3, "2026-01-01T00:00:00Z");
const newer = group("m", "Abc", 3, "2026-02-01T00:00:00Z");
// The backend leaves out a zero fraction, so as text ".250Z" sorts before "Z".
const wholeSecond = group("w", "Whole", 4, "2026-01-01T00:00:00Z");
const quarterLater = group("q", "Quarter", 4, "2026-01-01T00:00:00.250Z");
// Numbers, not text: 2 comes before 10.
const second = group("s", "S", 2);
const tenth = group("t", "T", 10);
// Equal sort_order and created_at: ids and names sort opposite to the input order.
const tiedFirst = group("k2", "Yard", 5);
const tiedSecond = group("k1", "Auto", 5);
const archived = { ...group("h", "Old", 0), archived: true };

// R-128, D-29, D-16
describe("groupEnvelopeRows", () => {
  it.each([
    ["orders groups by sort_order and puts rows with no known group last",
      [e1, e2, e3, e4, unassigned], [g1, g2],
      [under(g2, e1), under(g1, e2), under(null, e3, e4, unassigned)]],
    ["keeps the row order inside a group and inside the null group",
      [a, x, b, y, c], [g1],
      [under(g1, a, b, c), under(null, x, y)]],
    ["breaks a sort_order tie by created_at",
      [row("p", "m"), row("q", "n")], [newer, older],
      [under(older, row("q", "n")), under(newer, row("p", "m"))]],
    ["compares created_at as an instant, not as text",
      [row("p", "q"), row("q", "w")], [quarterLater, wholeSecond],
      [under(wholeSecond, row("q", "w")), under(quarterLater, row("p", "q"))]],
    ["keeps the input order of groups with equal sort_order and created_at",
      [row("p", "k1"), row("q", "k2")], [tiedFirst, tiedSecond],
      [under(tiedFirst, row("q", "k2")), under(tiedSecond, row("p", "k1"))]],
    ["keeps the heading and the row of an archived group",
      [e2, row("p", "h")], [g1, archived],
      [under(archived, row("p", "h")), under(g1, e2)]],
    ["compares sort_order as a number",
      [row("p", "t"), row("q", "s")], [tenth, second],
      [under(second, row("q", "s")), under(tenth, row("p", "t"))]],
    ["omits a group with no rows and the null group when it is empty",
      [e2], [g1, g2],
      [under(g1, e2)]],
    ["puts every row in the null group when there are no groups",
      [e1, e3, unassigned], [],
      [under(null, e1, e3, unassigned)]],
    ["returns [] for no rows and no groups", [], [], []],
    ["returns [] for groups with no rows", [], [g1, g2], []],
  ])("%s", (_name, rows, groups, expected) => {
    const inRows = freeze(structuredClone(rows));
    const inGroups = freeze(structuredClone(groups));
    expect(groupEnvelopeRows(inRows, inGroups)).toEqual(expected);
    expect(inRows).toEqual(rows);
    expect(inGroups).toEqual(groups);
  });
});
