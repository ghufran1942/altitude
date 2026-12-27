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
