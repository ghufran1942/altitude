import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as store from "../../lib/budget/budgetStore.js";
import { themeFor } from "../../theme/tokens.js";
import { BudgetView } from "./BudgetView.jsx";

vi.mock("../../lib/budget/budgetStore.js", () => ({
  listAccounts: vi.fn(),
  listEnvelopes: vi.fn(),
  listCategoryGroups: vi.fn(),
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

/** The view of a signed-in user, with one account and the given month. An Error as `groups` fails that read. */
function renderView({ groups = [], envelopes = [], transactions = [] }) {
  store.listAccounts.mockResolvedValue([{ id: "a1", name: "Checking", kind: "checking", archived: false }]);
  store.listEnvelopes.mockResolvedValue(envelopes);
  if (groups instanceof Error) store.listCategoryGroups.mockRejectedValue(groups);
  else store.listCategoryGroups.mockResolvedValue(groups);
  store.listMonth.mockResolvedValue(transactions);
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
