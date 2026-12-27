import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import * as store from "../../lib/budget/budgetStore.js";
import { themeFor } from "../../theme/tokens.js";
import { BudgetView } from "./BudgetView.jsx";

vi.mock("../../lib/budget/budgetStore.js", () => ({
  listAccounts: vi.fn(),
  listEnvelopes: vi.fn(),
  listCategoryGroups: vi.fn(),
  listAllocations: vi.fn(),
  listMonth: vi.fn(),
  monthlyTotals: vi.fn(),
  accountTotals: vi.fn(),
  getPaycheck: vi.fn(),
  listStarting: vi.fn(),
  existingHashes: vi.fn(),
}));

const group = (id, name, sort_order, more) =>
  ({ id, name, sort_order, archived: false, created_at: "2026-01-01T00:00:00Z", ...more });
const envelope = (id, name, more) =>
  ({ id, name, icon: "*", kind: "spending", limit_cents: null, archived: false, ...more });
const spend = (id, envelope_id, cents) => ({
  id, envelope_id, amount_cents: -cents, account_id: "a1", date: "2026-01-02",
  payee: `payee ${id}`, kind: "normal",
});

/** The view of a signed-in user, with one account and the given month. An Error as `groups` or `allocations` fails that read; a function gets the month. */
function renderView({ groups = [], envelopes = [], transactions = [], allocations = [], totals = [] }) {
  store.listAccounts.mockResolvedValue([{ id: "a1", name: "Checking", kind: "checking", archived: false }]);
  store.listEnvelopes.mockResolvedValue(envelopes);
  if (groups instanceof Error) store.listCategoryGroups.mockRejectedValue(groups);
  else store.listCategoryGroups.mockResolvedValue(groups);
  store.listMonth.mockResolvedValue(transactions);
  if (allocations instanceof Error) store.listAllocations.mockRejectedValue(allocations);
  else if (typeof allocations === "function") store.listAllocations.mockImplementation(async (_u, m) => allocations(m));
  else store.listAllocations.mockResolvedValue(allocations);
  store.monthlyTotals.mockResolvedValue(totals);
  render(<BudgetView C={themeFor(false)} font="sans-serif" display="sans-serif" userId="u1" onToast={vi.fn()} />);
}

beforeEach(() => {
  vi.resetAllMocks();
  for (const read of [store.monthlyTotals, store.accountTotals, store.listStarting]) read.mockResolvedValue([]);
  store.getPaycheck.mockResolvedValue(null);
  store.existingHashes.mockResolvedValue(new Set());
});

const headings = async () => (await screen.findAllByRole("heading")).map((h) => h.textContent);
/** The text that an element holds itself, which leaves out the icon span of a row. */
const ownText = (el) =>
  [...el.childNodes].filter((n) => n.nodeType === Node.TEXT_NODE).map((n) => n.textContent).join("");
/** The group headings and envelope names on screen, in document order. */
const outline = (names) => screen.getAllByText((text) => names.includes(text)).map(ownText);

describe("BudgetView: By envelope list", () => {
  // R-140, R-128, D-29: group order is not server order; inside a group, spent descending.
  it("puts each row under its group heading in display order, with Other last", async () => {
    renderView({
      groups: [
        group("g1", "Everyday", 1),
        group("g2", "Bills", 0),
        group("g3", "Unused", 2),
        group("g4", "Retired", 3, { archived: true }),
      ],
      envelopes: [
        envelope("e1", "Groceries", { group_id: "g1" }),
        envelope("e2", "Dining", { group_id: "g1" }),
        envelope("e3", "Rent", { group_id: "g2" }),
        envelope("e4", "Fun", { group_id: null }),
        envelope("e5", "Gifts", { group_id: "gx" }),
        envelope("e6", "Misc"), // a local row without the key group_id
        envelope("e7", "Cable", { group_id: "g4" }),
      ],
      transactions: [
        spend("t1", "e1", 1000), spend("t2", "e2", 3000), spend("t3", "e3", 200),
        spend("t4", "e4", 500), spend("t5", "e5", 900), spend("t6", "e6", 100),
        spend("t7", "e7", 400), spend("t8", null, 700),
      ],
    });

    expect(await headings()).toEqual(["Bills", "Everyday", "Retired", "Other"]);
    const expected = [
      "Bills", "Rent",
      "Everyday", "Dining", "Groceries",
      "Retired", "Cable",
      "Other", "Gifts", "Unassigned", "Fun", "Misc",
    ];
    expect(outline([...expected, "Unused"])).toEqual(expected);
  });

  // R-140: with no groups, every row has no group.
  it("shows every row under Other when there are no category groups", async () => {
    renderView({
      envelopes: [envelope("e1", "Groceries", { group_id: null }), envelope("e2", "Rent", { group_id: null })],
      transactions: [spend("t1", "e1", 100), spend("t2", "e2", 200)],
    });

    expect(await headings()).toEqual(["Other"]);
    expect(outline(["Other", "Groceries", "Rent"])).toEqual(["Other", "Rent", "Groceries"]);
  });

  // R-140, D-29: a heading shows only when it has rows.
  it("shows no Other heading when every row has a group", async () => {
    renderView({
      groups: [group("g1", "Bills", 0)],
      envelopes: [envelope("e1", "Rent", { group_id: "g1" })],
      transactions: [spend("t1", "e1", 100)],
    });

    expect(await headings()).toEqual(["Bills"]);
    expect(screen.queryByText("Other")).not.toBeInTheDocument();
  });

  // R-140, Defaults "Error behaviour": a failed read is reported as the other budget reads are.
  it("shows the error text when the category groups cannot be loaded", async () => {
    renderView({
      groups: new Error("load category groups: boom"),
      envelopes: [envelope("e1", "Rent", { group_id: null })],
    });

    expect(await screen.findByText("load category groups: boom")).toBeInTheDocument();
  });
});

const allocation = (envelope_id, amount_cents, month = "2026-12") => ({ envelope_id, month, amount_cents });
/** A monthly total as the server gives it: spending is negative. */
const total = (envelope_id, month, cents) => ({ envelope_id, month, total_cents: -cents });
/** The "By envelope" row of an envelope: the parent of its name cell. */
const rowOf = async (name) => (await screen.findByText(name)).parentElement;
const barWidth = (row) => [...row.querySelectorAll("div")].find((d) => d.style.width.endsWith("%")).style.width;
const reference = (row) => within(row).queryByText(/^(limit|assigned|avg) /)?.textContent ?? null;

describe("BudgetView: envelope bar reference", () => {
  // Only Date is faked, so findBy keeps its real timers.
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date("2026-12-15T12:00:00Z"));
  });
  afterEach(() => vi.useRealTimers());

  // R-142, D-21: the limit, else the month allocation, else the average of the earlier months.
  it("measures each bar against the limit, else the allocation, else the average", async () => {
    renderView({
      envelopes: [
        envelope("e1", "Groceries"),
        envelope("e2", "Rent", { limit_cents: 20000 }),
        envelope("e3", "Dining"),
        envelope("e4", "Fun"),
      ],
      transactions: [
        spend("t1", "e1", 5000), spend("t2", "e2", 5000), spend("t3", "e3", 5000),
        spend("t4", "e4", 5000), spend("t5", null, 700),
      ],
      allocations: [allocation("e1", 25000), allocation("e2", 25000)],
      totals: [total("e1", "2026-11", 10000), total("e3", "2026-11", 10000)],
    });

    const expected = [
      ["Groceries", "assigned $250.00", "20%"],
      ["Rent", "limit $200.00", "25%"],
      ["Dining", "avg $100.00", "50%"],
      ["Fun", null, "0%"],
      ["Unassigned", null, "0%"],
    ];
    const shown = [];
    for (const [name] of expected) {
      const row = await rowOf(name);
      shown.push([name, reference(row), barWidth(row)]);
    }
    expect(shown).toEqual(expected);
  });

  // R-142, D-21: spending above the allocation fills the bar and is marked as it is for the other references.
  it("fills the bar and shows the excess when spending is above the allocation", async () => {
    renderView({
      envelopes: [envelope("e1", "Groceries")],
      transactions: [spend("t1", "e1", 30000)],
      allocations: [allocation("e1", 25000)],
    });

    const row = await rowOf("Groceries");
    expect(reference(row)).toBe("assigned $250.00");
    expect(barWidth(row)).toBe("100%");
    expect(within(row).getByText("over $50.00")).toBeInTheDocument();
  });

  // R-142, R-129: an allocation of 0 is an amount, so the average does not replace it.
  it("shows an allocation of 0 as assigned, not the average", async () => {
    renderView({
      envelopes: [envelope("e1", "Groceries")],
      transactions: [spend("t1", "e1", 5000)],
      allocations: [allocation("e1", 0)],
      totals: [total("e1", "2026-11", 10000)],
    });

    expect(reference(await rowOf("Groceries"))).toBe("assigned $0.00");
  });

  // R-142: the allocation is that of the month on show.
  it("uses the allocation of the month on show after a month change", async () => {
    const byMonth = { "2026-12": [allocation("e1", 25000)], "2026-11": [allocation("e1", 40000, "2026-11")] };
    renderView({
      envelopes: [envelope("e1", "Groceries")],
      transactions: [spend("t1", "e1", 10000)],
      totals: [total("e1", "2026-09", 20000)],
      allocations: (month) => byMonth[month] ?? [],
    });

    expect(await screen.findByText("assigned $250.00")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Previous month" }));
    expect(await screen.findByText("assigned $400.00")).toBeInTheDocument();
    expect(barWidth(await rowOf("Groceries"))).toBe("25%");
    fireEvent.click(screen.getByRole("button", { name: "Previous month" }));
    expect(await screen.findByText("avg $200.00")).toBeInTheDocument();
    expect(screen.queryByText(/^assigned /)).not.toBeInTheDocument();
  });

  // R-142, Defaults "Error text": a failed read is reported as the other budget reads are.
  it("shows the error text when the allocations cannot be loaded", async () => {
    renderView({
      envelopes: [envelope("e1", "Rent")],
      allocations: new Error("load allocations: boom"),
    });

    expect(await screen.findByText("load allocations: boom")).toBeInTheDocument();
  });
});
