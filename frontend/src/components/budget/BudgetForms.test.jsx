import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as store from "../../lib/budget/budgetStore.js";
import { themeFor } from "../../theme/tokens.js";
import { BudgetView } from "./BudgetView.jsx";

vi.mock("../../lib/budget/budgetStore.js", () => ({
  listAccounts: vi.fn(),
  listEnvelopes: vi.fn(),
  listCategoryGroups: vi.fn(),
  createCategoryGroup: vi.fn(),
  updateEnvelope: vi.fn(),
  listAllocations: vi.fn(),
  listMonth: vi.fn(),
  monthlyTotals: vi.fn(),
  accountTotals: vi.fn(),
  getPaycheck: vi.fn(),
  listStarting: vi.fn(),
  existingHashes: vi.fn(),
}));
// The view reads the sync status too; `null` means that the server has no sync.
vi.mock("../../lib/budget/syncStore.js", () => ({ getSyncStatus: async () => null, runSync: async () => null }));

const group = (id, name, sort_order) =>
  ({ id, name, sort_order, archived: false, created_at: "2026-01-01T00:00:00Z" });
const envelope = (id, name, more) =>
  ({ id, name, icon: "*", kind: "normal", limit_cents: null, sort_order: 0, archived: false, ...more });

const GROUPS = [group("g1", "Everyday", 0), group("g2", "Savings goals", 1)];
const NAMES = GROUPS.map((g) => g.name);

beforeEach(() => {
  vi.resetAllMocks();
  for (const read of [store.listMonth, store.monthlyTotals, store.accountTotals, store.listStarting,
    store.listAllocations]) read.mockResolvedValue([]);
  store.listAccounts.mockResolvedValue([{ id: "a1", name: "Checking", kind: "checking", archived: false }]);
  store.listCategoryGroups.mockResolvedValue(GROUPS);
  store.getPaycheck.mockResolvedValue(null);
  store.existingHashes.mockResolvedValue(new Set());
});

/** Opens the envelope manager of a signed-in user who has one envelope, `Groceries`. */
async function openManager(more) {
  store.listEnvelopes.mockResolvedValue([envelope("e1", "Groceries", more)]);
  const onToast = vi.fn();
  render(<BudgetView C={themeFor(false)} font="sans-serif" display="sans-serif" userId="u1" onToast={onToast} />);
  fireEvent.click(await screen.findByRole("button", { name: "Envelopes" }));
  await screen.findByLabelText("Icon for Groceries");
  return onToast;
}

/** The group choice in the row of the envelope. */
const groupSelect = () =>
  within(screen.getByLabelText("Icon for Groceries").parentElement).getByRole("combobox");
const chosen = () => groupSelect().selectedOptions[0].textContent;
/** The one choice that is not a group. */
const noneOption = () => {
  const others = [...groupSelect().options].filter((o) => !NAMES.includes(o.textContent));
  expect(others).toHaveLength(1);
  return others[0];
};
const choose = (name) => {
  const option = name === null ? noneOption()
    : within(groupSelect()).getByRole("option", { name });
  fireEvent.change(groupSelect(), { target: { value: option.value } });
};
const newGroupInput = () => screen.getByPlaceholderText(/new group/i);

describe("EnvelopeManager: group of an envelope", () => {
  // R-141: the choice shows the envelope's group. Defaults "Empty, missing and absent values":
  // no group, an unknown group and no key `group_id` all count as no group.
  it.each([
    ["a group", { group_id: "g2" }, "Savings goals"],
    ["group_id null", { group_id: null }, null],
    ["an unknown group", { group_id: "gx" }, null],
    ["no key group_id", {}, null],
  ])("shows the current choice for an envelope with %s", async (_case, more, name) => {
    await openManager(more);

    expect(chosen()).toBe(name ?? noneOption().textContent);
    expect(within(groupSelect()).getAllByRole("option")).toHaveLength(NAMES.length + 1);
  });

  // R-141: select group G -> updateEnvelope(id, {group_id: G}); select none -> {group_id: null}.
  it.each([
    ["a first group", null, "Everyday", "g1"],
    ["another group", "g1", "Savings goals", "g2"],
    ["none", "g1", null, null],
  ])("saves the choice of %s", async (_case, before, name, group_id) => {
    await openManager({ group_id: before });

    choose(name);

    expect(store.updateEnvelope.mock.calls).toEqual([["e1", { group_id }]]);
    expect(chosen()).toBe(name ?? noneOption().textContent);
  });

  // R-141, Defaults "Error and message text": the server text is shown by the existing toast.
  it("shows the server text when the choice cannot be saved", async () => {
    store.updateEnvelope.mockRejectedValue(new Error("update envelope: Category group not found."));
    const onToast = await openManager({ group_id: null });

    choose("Everyday");

    await waitFor(() => expect(onToast).toHaveBeenCalledWith("update envelope: Category group not found."));
  });
});

describe("EnvelopeManager: new group", () => {
  // R-141: new group "Bills" -> createCategoryGroup with {name: "Bills"}; the new group can be chosen.
  it.each([
    ["the Enter key", (input) => fireEvent.keyDown(input, { key: "Enter" })],
    ["the button beside the name", (input) =>
      fireEvent.click(within(input.parentElement).getByRole("button"))],
  ])("creates the group with %s and offers it as a choice", async (_case, submit) => {
    store.createCategoryGroup.mockImplementation(async () => {
      store.listCategoryGroups.mockResolvedValue([...GROUPS, group("g3", "Bills", 2)]);
      return group("g3", "Bills", 2);
    });
    await openManager({ group_id: null });

    fireEvent.change(newGroupInput(), { target: { value: "Bills" } });
    submit(newGroupInput());

    expect(await within(groupSelect()).findByRole("option", { name: "Bills" })).toHaveValue("g3");
    expect(store.createCategoryGroup.mock.calls).toEqual([["u1", { name: "Bills" }]]);
    expect(store.updateEnvelope).not.toHaveBeenCalled();
  });

  // R-141, Defaults "Error and message text": a refused create is shown and adds no choice.
  it("shows the server text when the group cannot be created", async () => {
    store.createCategoryGroup.mockRejectedValue(new Error("create category group: boom"));
    const onToast = await openManager({ group_id: null });

    fireEvent.change(newGroupInput(), { target: { value: "Bills" } });
    fireEvent.keyDown(newGroupInput(), { key: "Enter" });

    await waitFor(() => expect(onToast).toHaveBeenCalledWith("create category group: boom"));
    expect(within(groupSelect()).queryByRole("option", { name: "Bills" })).not.toBeInTheDocument();
  });
});
