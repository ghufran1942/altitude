import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { counts, endOfSubtree, migrateNodes, rollUp } from "./tree.js";
import { deadlineState, keysBetween, keyWeekday, shiftKey, sinceLabel, threeWeeks, todayKey } from "./dates.js";
import { dayMarks, doneOn, nextMark, recordedOn, streakFrom, trackingMode } from "./habits.js";
import { addReset, daysBetween, removeReset, sinceStats } from "./since.js";

/* All tests run in UTC (vite.config.js) on a fixed clock: 2026-03-18 10:00. */
const NOW = new Date("2026-03-18T10:00:00Z");
beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
});
afterEach(() => vi.useRealTimers());

const node = (id, parentId, extra = {}) => ({ id, parentId, title: id, done: false, ...extra });

describe("tree", () => {
  it("rollUp: a parent is done when every child is done", () => {
    const out = rollUp([node("p", null), node("a", "p", { done: true }), node("b", "p", { done: true })]);
    expect(out.find((n) => n.id === "p").done).toBe(true);
    const open = rollUp([node("p", null, { done: true }), node("a", "p", { done: true }), node("b", "p")]);
    expect(open.find((n) => n.id === "p").done).toBe(false);
  });

  it("rollUp: works through several levels", () => {
    const out = rollUp([node("y", null), node("m", "y"), node("t", "m", { done: true })]);
    expect(out.map((n) => [n.id, n.done])).toEqual([["y", true], ["m", true], ["t", true]]);
  });

  it("rollUp: an empty heading does not count; a heading with items does", () => {
    const list = [node("p", null), node("a", "p", { done: true }), node("h", "p", { type: "heading" })];
    expect(rollUp(list).find((n) => n.id === "p").done).toBe(true);
    const withKid = [...list, node("x", "h")];
    expect(rollUp(withKid).find((n) => n.id === "p").done).toBe(false);
  });

  it("rollUp: returns depth-first order and keeps orphans", () => {
    const out = rollUp([node("b", "a"), node("c", null), node("a", null), node("lost", "nope")]);
    expect(out.map((n) => n.id)).toEqual(["c", "a", "b", "lost"]);
  });

  it("rollUp: does not change its input", () => {
    const list = [node("p", null), node("a", "p", { done: true })];
    rollUp(list);
    expect(list[0].done).toBe(false);
  });

  it("counts: plain items always count", () => {
    expect(counts(node("a", null), new Map())).toBe(true);
    expect(counts(node("h", null, { type: "heading" }), new Map())).toBe(false);
  });

  it("migrateNodes: inverts the old collapsed flag and drops level", () => {
    expect(migrateNodes([{ id: "a", collapsed: false, level: 2 }, { id: "b", collapsed: true }]))
      .toEqual([{ id: "a", expanded: true }, { id: "b" }]);
  });

  it("endOfSubtree: index just past a node and its descendants", () => {
    const list = rollUp([node("a", null), node("a1", "a"), node("a1x", "a1"), node("b", null)]);
    expect(endOfSubtree(list, 0)).toBe(3);
    expect(endOfSubtree(list, 3)).toBe(4);
  });
});

describe("dates", () => {
  it("todayKey uses the local date", () => {
    expect(todayKey()).toBe("2026-03-18");
  });

  it("shiftKey crosses month and year ends", () => {
    expect(shiftKey("2026-03-01", -1)).toBe("2026-02-28");
    expect(shiftKey("2024-02-28", 1)).toBe("2024-02-29");
    expect(shiftKey("2026-12-31", 1)).toBe("2027-01-01");
  });

  it("keysBetween lists days newest first, both ends included", () => {
    expect(keysBetween("2026-02-27", "2026-03-02")).toEqual(["2026-03-02", "2026-03-01", "2026-02-28", "2026-02-27"]);
    expect(keysBetween("2026-03-02", "2026-03-01")).toEqual([]);
  });

  it("keyWeekday counts from Monday", () => {
    expect(keyWeekday("2026-03-16")).toBe(0); // Monday
    expect(keyWeekday("2026-03-22")).toBe(6); // Sunday
  });

  it("threeWeeks gives three Monday-aligned weeks ending with this week", () => {
    const w = threeWeeks("2026-03-18");
    expect(w).toHaveLength(3);
    expect(w[0][0]).toBe("2026-03-02");
    expect(w[2][6]).toBe("2026-03-22");
  });

  it("deadlineState: overdue, soon (within 24 h), future", () => {
    expect(deadlineState(null)).toBe(null);
    expect(deadlineState("2026-03-18T09:59:00Z")).toBe("overdue");
    expect(deadlineState("2026-03-19T09:00:00Z")).toBe("soon");
    expect(deadlineState("2026-03-20T10:00:00Z")).toBe("future");
  });

  it("sinceLabel", () => {
    expect(sinceLabel(null)).toBe("Never");
    expect(sinceLabel("2026-03-18")).toBe("Today");
    expect(sinceLabel("2026-03-17")).toBe("Yesterday");
    expect(sinceLabel("2026-03-08")).toBe("10d ago");
    expect(sinceLabel("2025-01-01")).toBe("2025-01-01");
  });
});

describe("habits", () => {
  it("streakFrom: current run counts from today, or from yesterday if today is open", () => {
    expect(streakFrom(new Set(["2026-03-18", "2026-03-17", "2026-03-16"])).current).toBe(3);
    expect(streakFrom(new Set(["2026-03-17", "2026-03-16"])).current).toBe(2);
    expect(streakFrom(new Set(["2026-03-15"])).current).toBe(0);
  });

  it("streakFrom: best is the longest run ever", () => {
    const s = streakFrom(new Set(["2026-01-01", "2026-01-02", "2026-01-03", "2026-01-04", "2026-03-18"]));
    expect(s).toEqual({ current: 1, best: 4 });
  });

  it("trackingMode: prayers use quality marks, other habits a tick", () => {
    expect(trackingMode({ schedule: { kind: "prayer" } })).toBe("quality");
    expect(trackingMode({})).toBe("check");
    expect(trackingMode({ tracking: "quality" })).toBe("quality");
  });

  it("nextMark: a tick toggles; quality cycles on time → delayed → missed → clear", () => {
    expect(nextMark(null, "check")).toBe(true);
    expect(nextMark(true, "check")).toBe(null);
    expect(nextMark(null, "quality")).toBe("green");
    expect(nextMark("green", "quality")).toBe("yellow");
    expect(nextMark("yellow", "quality")).toBe("red");
    expect(nextMark("red", "quality")).toBe(null);
    expect(nextMark(true, "quality")).toBe("green");
  });

  it("a missed mark is recorded but not done", () => {
    const log = { "2026-03-18": { a: "red", b: "yellow", c: true } };
    expect(doneOn(log, "2026-03-18", "a")).toBe(false);
    expect(recordedOn(log, "2026-03-18", "a")).toBe(true);
    expect(doneOn(log, "2026-03-18", "b")).toBe(true);
    expect(doneOn(log, "2026-03-18", "c")).toBe(true);
    expect(dayMarks(log, "2026-03-18", ["a", "b", "c", "d"])).toEqual({ green: 0, yellow: 1, red: 1, tick: 1 });
  });
});

describe("since", () => {
  it("daysBetween is not shifted by daylight saving", () => {
    expect(daysBetween("2026-03-01", "2026-03-18")).toBe(17);
    expect(daysBetween("2026-03-07", "2026-03-09")).toBe(2);
  });

  it("addReset: sorted, no duplicates, future dates clamp to today", () => {
    let log = addReset({}, "x", "2026-03-10");
    log = addReset(log, "x", "2026-03-01");
    expect(log.x).toEqual(["2026-03-01", "2026-03-10"]);
    expect(addReset(log, "x", "2026-03-10")).toBe(log);
    expect(addReset({}, "x", "2027-01-01").x).toEqual(["2026-03-18"]);
  });

  it("removeReset drops the item when its list empties", () => {
    expect(removeReset({ x: ["2026-03-01"] }, "x", "2026-03-01")).toEqual({});
  });

  it("sinceStats: days since the last reset, best gap and record", () => {
    const item = { id: "x", kind: "reset", createdAt: "2026-01-01" };
    const log = { x: ["2026-01-11", "2026-02-01"] };
    const s = sinceStats(item, log);
    expect(s.days).toBe(45);          // 1 Feb → 18 Mar
    expect(s.best).toBe(45);
    expect(s.isRecord).toBe(true);    // past the 10- and 21-day gaps
    expect(s.next).toBe(100);
    expect(s.toNext).toBe(55);
  });

  it("sinceStats: anchor items count from their date", () => {
    const s = sinceStats({ id: "a", kind: "anchor", anchorDate: "2026-03-11" }, {});
    expect(s).toMatchObject({ kind: "anchor", days: 7, next: 30, best: null });
  });
});
