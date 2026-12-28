import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as store from "../../lib/budget/budgetStore.js";
import { themeFor } from "../../theme/tokens.js";
import { TransactionForm } from "./BudgetForms.jsx";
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

describe("EnvelopeManager: archived groups and help text", () => {
  // R-141: an archived group is offered only to the envelope that is in it now.
  it.each([["h", ["No group", "G", "H"]], ["g", ["No group", "G"]]])(
    "offers for an envelope in group %s the active groups and its own", async (group_id, names) => {
      store.listCategoryGroups.mockResolvedValue([group("g", "G", 0),
        { ...group("h", "H", 1), archived: true }, { ...group("k", "K", 2), archived: true }]);
      await openManager({ group_id });
      expect([...groupSelect().options].map((o) => o.textContent)).toEqual(names);
    });

  // R-224, D-21: the help text names the two sources of a blank limit.
  it("says what a blank limit uses", async () => {
    await openManager();
    const help = screen.getByText(/A monthly limit turns/);
    for (const sentence of [
      "A monthly limit turns that envelope's bar into progress against the limit and "
        + "warns you once the month's spending goes past it.",
      "Leave it blank to use the amount assigned for the month, or the trailing three-month "
        + "average when there is none.",
      "Archiving an envelope hides it from the pickers but keeps every past transaction attached to it.",
    ]) expect(help).toHaveTextContent(sentence);
    expect(help).not.toHaveTextContent("fall back");
  });
});

const ACCOUNTS = [{ id: "a1", name: "Checking" }, { id: "a2", name: "Old savings", archived: true }];
const ENVELOPES = [envelope("e1", "Groceries"), envelope("e2", "Old", { archived: true }),
  envelope("e3", "Card", { kind: "payment" })];
const part = (amount_cents, more) => ({ amount_cents, envelope_id: null, transfer_account_id: null, ...more });
/** A stored row of -100.00 with parts of -60.00 and -40.00. */
const splitRow = (more) => ({ id: "t1", date: "2026-01-05", account_id: "a1", kind: "normal",
  amount_cents: -10000, envelope_id: null, splits: [part(-6000, more), part(-4000)] });

function openForm(initial, accounts = ACCOUNTS) {
  const onSave = vi.fn();
  const view = render(<TransactionForm C={themeFor(false)} font="sans-serif" accounts={accounts}
    envelopes={ENVELOPES} initial={initial} onSave={onSave} />);
  return { ...view, onSave, user: userEvent.setup() };
}

const button = (name) => screen.queryByRole("button", { name });
const field = (n) => screen.queryByRole("textbox", { name: `Part ${n} amount` });
const partSelect = (n) => screen.getByRole("combobox", { name: `Part ${n} envelope` });
const values = (select) => [...select.options].map((o) => o.value);
/* The amount and envelope fields of the form itself, not those of a part. */
const total = () => screen.getAllByPlaceholderText("0.00")
  .find((i) => !/^Part /.test(i.getAttribute("aria-label") ?? ""));
const formEnvelope = () => screen.queryAllByRole("combobox")
  .filter((s) => !/^Part /.test(s.getAttribute("aria-label") ?? ""))
  .find((s) => values(s).includes("e1"));
const save = (user) => user.click(button(/^(Add transaction|Save changes)$/));

describe("TransactionForm: split", () => {
  // R-214: `Split` starts two empty parts in place of the envelope choice; the choice returns
  // with its earlier value only when the last part is removed.
  it("swaps the envelope choice for two empty parts until the last part is removed", async () => {
    const { user, onSave } = openForm();
    await user.selectOptions(formEnvelope(), "e1");
    await user.click(button("Split"));

    expect([field(1).value, field(2).value, field(3)]).toEqual(["", "", null]);
    expect([partSelect(1).value, partSelect(2).value]).toEqual(["", ""]);
    expect(formEnvelope()).toBeUndefined();
    expect(button("Split")).not.toBeInTheDocument();

    await user.click(button("Remove part 2"));
    expect(formEnvelope()).toBeUndefined();
    expect(button("Split")).not.toBeInTheDocument();

    await user.click(button("Remove part 1"));
    expect(formEnvelope()).toHaveValue("e1");
    expect(button("Split")).toBeInTheDocument();
    expect(button("Add part")).not.toBeInTheDocument();

    await user.type(total(), "100");
    await save(user);
    expect(onSave.mock.calls[0][0]).toMatchObject({ envelope_id: "e1" });
    expect(onSave.mock.calls[0][0]).not.toHaveProperty("splits");
  });

  // R-214: a transfer hides the editor; the parts come back unchanged.
  it("hides the editor for a transfer and shows the same parts afterwards", async () => {
    const { user } = openForm();
    await user.type(total(), "100");
    await user.click(button("Split"));
    await user.type(field(1), "60");
    await user.selectOptions(partSelect(1), "e1");

    await user.click(button("Transfer"));
    expect(button("Split")).not.toBeInTheDocument();
    expect(button("Add part")).not.toBeInTheDocument();
    expect(field(1)).not.toBeInTheDocument();

    await user.click(button("Spending / income"));
    expect([field(1).value, field(2).value]).toEqual(["60", ""]);
    expect(partSelect(1)).toHaveValue("e1");
    expect(button("Split")).not.toBeInTheDocument();
  });

  // R-214: the button is for kind `normal` only.
  it("offers the split for a normal row and not for a starting balance", () => {
    const row = { id: "t1", account_id: "a1", amount_cents: 10000 };
    const normal = openForm({ ...row, kind: "normal" });
    expect(button("Split")).toBeInTheDocument();
    normal.unmount();

    openForm({ ...row, kind: "starting" });
    expect(button("Split")).not.toBeInTheDocument();
    expect(button("Add part")).not.toBeInTheDocument();
  });

  // R-214, R-143: a stored split opens in the editor, which also gets the archived envelope of a
  // part and the archived account of a transfer part.
  it("opens a stored split in the editor", () => {
    openForm(splitRow({ envelope_id: "e2", transfer_account_id: "a2" }));
    expect([field(1).value, field(2).value, field(3)]).toEqual(["60.00", "40.00", null]);
    expect(partSelect(1)).toHaveValue("e2");
    expect(values(partSelect(2))).toEqual(["", "e1"]);
    expect(screen.getByText("Transfer: Old savings")).toBeInTheDocument();
    expect(formEnvelope()).toBeUndefined();
    expect(button("Split")).not.toBeInTheDocument();
  });

  // R-143: the save carries the parts, with the sign of the transaction, and no envelope.
  it.each([["Outflow", -1, "Unassigned"], ["Inflow", 1, "Income (no envelope)"]])(
    "saves the parts of an %s with envelope_id null", async (direction, sign, none) => {
      const { user, onSave, container } = openForm();
      await user.click(button(direction));
      await user.type(total(), "100.00");
      await user.selectOptions(formEnvelope(), "e1");
      await user.click(button("Split"));
      expect(container).toHaveTextContent("Remaining: $100.00");
      expect(partSelect(1).options[0]).toHaveTextContent(none);
      await user.type(field(1), "60.00");
      await user.selectOptions(partSelect(1), "e1");
      await user.type(field(2), "40.00");
      await save(user);

      expect(onSave).toHaveBeenCalledTimes(1);
      expect(onSave.mock.calls[0][0]).toMatchObject({ amount_cents: sign * 10000, envelope_id: null });
      expect(onSave.mock.calls[0][0].splits).toEqual([
        expect.objectContaining(part(sign * 6000, { envelope_id: "e1" })),
        expect.objectContaining(part(sign * 4000)),
      ]);
    });

  // R-143: the splitError text blocks the save.
  it.each([
    ["parts that do not add up", ["60.00", "30.00"], "split amounts must add up to amount_cents"],
    ["one part", ["100.00"], "a split needs 2 to 100 parts"],
  ])("refuses to save %s", async (_case, amounts, text) => {
    const { user, onSave } = openForm();
    await user.type(total(), "100.00");
    await user.click(button("Split"));
    if (amounts.length === 1) await user.click(button("Remove part 2"));
    for (const [i, value] of amounts.entries()) await user.type(field(i + 1), value);
    expect(screen.queryByText(text)).not.toBeInTheDocument();
    await save(user);

    expect(screen.getByText(text)).toBeInTheDocument();
    expect(onSave).not.toHaveBeenCalled();
  });

  // R-216: a new total leaves the parts and changes what remains.
  it("keeps the parts when the amount changes and saves once they add up again", async () => {
    const { user, onSave, container } = openForm(splitRow());
    await user.clear(total());
    await user.type(total(), "120.00");
    expect([field(1).value, field(2).value]).toEqual(["60.00", "40.00"]);
    expect(container).toHaveTextContent("Remaining: $20.00");
    await save(user);
    expect(screen.getByText("split amounts must add up to amount_cents")).toBeInTheDocument();
    expect(onSave).not.toHaveBeenCalled();

    await user.clear(field(2));
    await user.type(field(2), "60.00");
    expect(container).toHaveTextContent("Remaining: $0.00");
    await save(user);
    expect(onSave).toHaveBeenCalledTimes(1);
    expect(onSave.mock.calls[0][0]).toMatchObject({ amount_cents: -12000, envelope_id: null });
    expect(onSave.mock.calls[0][0].splits.map((p) => p.amount_cents)).toEqual([-6000, -6000]);
  });
});

const fields = () => [field(1).value, field(2).value];
const saved = (onSave) => onSave.mock.calls[0][0];
/** A stored row of -100.00: -60.00 in `e1` and a transfer part of -40.00. */
const mixedParts = (sign, envelope_id = "e1") =>
  [part(sign * 6000, { envelope_id }), part(sign * 4000, { transfer_account_id: "a2" })];
const mixedRow = (sign = -1) => ({ ...splitRow(), amount_cents: sign * 10000, splits: mixedParts(sign) });

describe("TransactionForm: sign of the parts", () => {
  // R-215, D-66: the parts follow the sign of the transaction, so the fields do not change.
  // `envelope` null: part 1 is also edited, so that the parts differ from the stored ones.
  it.each([
    ["Inflow", ["Inflow"], 1, "e1"],
    ["Inflow and back to Outflow", ["Inflow", "Outflow"], -1, null],
    ["Outflow, which is already chosen", ["Outflow"], -1, null],
  ])("keeps the fields and signs the parts for %s", async (_case, clicks, sign, envelope) => {
    const { user, onSave } = openForm(mixedRow());
    if (envelope === null) await user.selectOptions(partSelect(1), "");
    for (const name of clicks) {
      await user.click(button(name));
      expect(fields()).toEqual(["60.00", "40.00"]);
    }
    await save(user);
    expect(saved(onSave).amount_cents).toBe(sign * 10000);
    expect(saved(onSave).splits).toEqual(mixedParts(sign, envelope));
  });

  // R-215, A115: an outflow amount that becomes empty or 0 changes the sign the editor sees.
  it.each([["empty", ""], ["0", "0"]])(
    "keeps the fields while the outflow amount is %s and after it", async (_case, text) => {
      const { user, onSave } = openForm(mixedRow());
      await user.selectOptions(partSelect(1), "");
      for (const value of [text, "100"]) {
        fireEvent.change(total(), { target: { value } });
        expect(fields()).toEqual(["60.00", "40.00"]);
      }
      await save(user);
      expect(saved(onSave).splits).toEqual(mixedParts(-1, null));
    });

  // R-215: an empty inflow amount has the same sign for the editor, so nothing is negated.
  it("leaves the parts when an inflow amount is emptied", () => {
    openForm(mixedRow(1));
    fireEvent.change(total(), { target: { value: "" } });
    expect(fields()).toEqual(["60.00", "40.00"]);
  });

  // R-215, A115: with no amount, a change of direction does not change the sign the editor sees.
  it("negates once when the direction changes while the amount is empty", async () => {
    const { user, onSave } = openForm(mixedRow());
    await user.clear(total());
    await user.click(button("Inflow"));
    expect(fields()).toEqual(["60.00", "40.00"]);
    await user.type(total(), "100");
    await save(user);
    expect(saved(onSave).splits).toEqual(mixedParts(1));
  });

  // R-215, A115: parts typed before the amount take the sign of the outflow.
  it("signs parts that were typed before the amount", async () => {
    const { user, onSave } = openForm();
    await user.click(button("Split"));
    await user.type(field(1), "60");
    await user.type(field(2), "40");
    await user.type(total(), "100");
    expect(fields()).toEqual(["60", "40"]);
    await save(user);
    expect(saved(onSave).splits).toEqual([part(-6000), part(-4000)]);
  });

  // R-215: a part of the opposite sign stays opposite; a part of 0 stays 0, not -0.
  it.each([
    ["of the opposite sign", -5000, 1000, "-10.00"],
    ["of 0", -6000, 0, ""],
  ])("keeps a part %s as it is on screen", async (_case, amount_cents, second, text) => {
    const { user, onSave } = openForm({ ...splitRow(), amount_cents,
      splits: [part(-6000), part(second)] });
    expect(fields()).toEqual(["60.00", text]);
    await user.click(button("Inflow"));
    expect(fields()).toEqual(["60.00", text]);
    await save(user);
    expect(saved(onSave).amount_cents).toBe(-amount_cents);
    expect(saved(onSave).splits).toEqual([part(6000), part(second === 0 ? 0 : -second)]);
  });
});

/** Parts as the server sends them: -60.00 in `e1` and -40.00, with `id` and `sort_order`. */
const STORED = [{ ...part(-6000, { envelope_id: "e1" }), id: "s1", sort_order: 0 },
  { ...part(-4000), id: "s2", sort_order: 1 }];
const storedRow = { ...splitRow(), splits: STORED };
const plainRow = { ...splitRow(), envelope_id: "e1", splits: [] };
const TWO_ACCOUNTS = [...ACCOUNTS, { id: "a3", name: "Savings" }];
const retype = async (user, input, text) => { await user.clear(input); await user.type(input, text); };
const toTransfer = async (user) => {
  await user.click(button("Transfer"));
  await user.selectOptions(screen.getAllByRole("combobox").find((s) => values(s).includes("") && values(s).includes("a3")), "a3");
};
const TRANSFER = { kind: "transfer", transfer_account_id: "a3", envelope_id: null };

describe("TransactionForm: splits in the saved value", () => {
  // R-199, D-67, A119: no key `splits` while the parts are as they were when the form opened.
  it.each([
    ["a new unsplit row", undefined, (user) => user.type(total(), "100"), {}],
    ["an edited unsplit row", plainRow, () => {}, { envelope_id: "e1" }],
    ["a new row that is split and then a transfer", undefined, async (user) => {
      await user.type(total(), "100");
      await user.click(button("Split"));
      await user.type(field(1), "60");
      await toTransfer(user);
    }, TRANSFER],
    ["a split row with a new note", storedRow,
      (user) => user.type(screen.getByPlaceholderText("Optional"), "x"), { note: "x", envelope_id: null }],
    ["a part envelope set and set back", storedRow, async (user) => {
      await user.selectOptions(partSelect(2), "e1");
      await user.selectOptions(partSelect(2), "");
    }, {}],
    ["a part amount changed and typed back", storedRow, async (user) => {
      await retype(user, field(1), "50");
      await retype(user, field(1), "60");
    }, {}],
    ["a direction changed and changed back", storedRow, async (user) => {
      await user.click(button("Inflow"));
      await user.click(button("Outflow"));
    }, { amount_cents: -10000 }],
  ])("has no splits key for %s", async (_case, row, act, more) => {
    const { user, onSave } = openForm(row, TWO_ACCOUNTS);
    await act(user);
    await save(user);
    expect(onSave).toHaveBeenCalledTimes(1);
    expect(saved(onSave)).toMatchObject(more);
    expect(saved(onSave)).not.toHaveProperty("splits");
  });

  // R-199, A87: a split row that is saved as a plain row or a transfer removes its parts.
  it.each([
    ["a plain row", async (user) => {
      await user.click(button("Remove part 2"));
      await user.click(button("Remove part 1"));
      await user.selectOptions(formEnvelope(), "e1");
    }, { kind: "normal", envelope_id: "e1", transfer_account_id: null }],
    ["a transfer", toTransfer, TRANSFER],
  ])("sends empty splits when a split row is saved as %s", async (_case, act, more) => {
    const { user, onSave } = openForm(storedRow, TWO_ACCOUNTS);
    await act(user);
    await save(user);
    expect(saved(onSave)).toMatchObject({ ...more, splits: [] });
  });

  // R-199: changed parts are all sent; the parts that were not edited keep `id` and `sort_order`.
  it.each([
    ["a part envelope", (user) => user.selectOptions(partSelect(2), "e1"),
      [STORED[0], expect.objectContaining(part(-4000, { envelope_id: "e1" }))]],
    ["two part amounts", async (user) => {
      await retype(user, field(1), "50");
      await retype(user, field(2), "50");
    }, [-5000, -5000].map((cents) => expect.objectContaining({ amount_cents: cents }))],
    ["one more part", (user) => user.click(button("Add part")), [...STORED, part(0)]],
    ["a stored part to a new part that looks the same", async (user) => {
      await user.click(button("Remove part 2"));
      await user.click(button("Add part"));
      await user.type(field(2), "40");
    }, [STORED[0], part(-4000)]],
    ["the order of the parts", async (user) => {
      await user.click(button("Remove part 1"));
      await user.click(button("Add part"));
      await user.type(field(2), "60");
      await user.selectOptions(partSelect(2), "e1");
    }, [STORED[1], part(-6000, { envelope_id: "e1" })]],
  ])("sends all parts after a change of %s", async (_case, act, splits) => {
    const { user, onSave } = openForm(storedRow);
    await act(user);
    await save(user);
    expect(onSave).toHaveBeenCalledTimes(1);
    expect(saved(onSave).splits).toEqual(splits);
  });

  // R-215: the sign changes while a transfer hides the parts; they follow it.
  it("signs the parts when the amount is typed while a transfer hides them", async () => {
    const { user, onSave } = openForm();
    await user.click(button("Split"));
    await user.type(field(1), "60");
    await user.type(field(2), "40");
    await user.click(button("Transfer"));
    await user.type(total(), "100");
    await user.click(button("Spending / income"));
    expect(fields()).toEqual(["60", "40"]);
    await save(user);
    expect(saved(onSave).splits).toEqual([part(-6000), part(-4000)]);
  });
});
