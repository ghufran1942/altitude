import { useState } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import SplitEditor from "./SplitEditor.jsx";

/* R-143: the editor adds and removes parts and shows the remaining amount.
   A typed amount takes the sign of amountCents (0 counts as inflow); a leading
   minus gives the opposite sign, which D-27 allows. */

const envelopes = [
  { id: "e1", name: "Food", icon: "F", kind: "normal" },
  { id: "e2", name: "Fun", icon: "G", kind: "normal" },
  { id: "old", name: "Old", icon: "O", kind: "normal", archived: true },
  { id: "card", name: "Card", icon: "C", kind: "payment" },
];
const accounts = [{ id: "x", name: "Checking" }, { id: "y", name: "Savings" },
  { id: "z", name: "Closed", archived: true }];

const part = (amount_cents, more) => ({ amount_cents, envelope_id: null, transfer_account_id: null, ...more });

/* The editor is controlled: the harness feeds onChange back into value. */
function setup(amountCents, initial = []) {
  const state = { parts: initial };
  function Harness() {
    const [value, setValue] = useState(initial);
    return (
      <SplitEditor C={{}} font="sans-serif" amountCents={amountCents} envelopes={envelopes}
        accounts={accounts} value={value} onChange={(next) => { state.parts = next; setValue(next); }} />
    );
  }
  const { container } = render(<Harness />);
  return { state, container, user: userEvent.setup() };
}

const amount = (n) => screen.getByRole("textbox", { name: `Part ${n} amount` });
const envelope = (n) => screen.getByRole("combobox", { name: `Part ${n} envelope` });
const button = (name) => screen.getByRole("button", { name });

describe("SplitEditor", () => {
  it("adds one empty part per click and shows the whole amount as remaining", async () => {
    const { state, container, user } = setup(-10000);
    expect(screen.queryByRole("textbox", { name: "Part 1 amount" })).not.toBeInTheDocument();
    expect(container).toHaveTextContent(/remaining:?\s*\$100\.00/i);

    await user.click(button("Add part"));
    expect(state.parts).toHaveLength(1);
    await user.click(button("Add part"));
    expect(state.parts).toHaveLength(2);
    expect(state.parts[1]).toMatchObject(part(0));
    expect(amount(2)).toHaveValue("");
  });

  it("stores typed amounts as cents with the sign of an outflow and shows what remains", async () => {
    const { state, container, user } = setup(-10000, [part(0), part(0)]);
    await user.type(amount(1), "60.00");
    await user.type(amount(2), "30");
    expect(state.parts.map((p) => p.amount_cents)).toEqual([-6000, -3000]);
    expect(amount(1)).toHaveValue("60.00");
    expect(container).toHaveTextContent(/remaining:?\s*\$10\.00/i);

    await user.clear(amount(2));
    await user.type(amount(2), "40.00");
    expect(state.parts.map((p) => p.amount_cents)).toEqual([-6000, -4000]);
    expect(container).toHaveTextContent(/remaining:?\s*\$0\.00/i);
  });

  it("keeps amounts positive for an inflow and shows an excess as a negative remainder", async () => {
    const { state, container, user } = setup(10000, [part(0), part(0)]);
    await user.type(amount(1), "60");
    await user.type(amount(2), "50.5");
    expect(state.parts.map((p) => p.amount_cents)).toEqual([6000, 5050]);
    expect(container).toHaveTextContent(/remaining:?\s*[-−]\$10\.50/i);
  });

  it("counts an empty or non-numeric amount as 0", async () => {
    const { state, container, user } = setup(-10000, [part(-6000)]);
    await user.clear(amount(1));
    expect(state.parts[0].amount_cents).toBe(0);
    await user.type(amount(1), "abc");
    expect(state.parts[0].amount_cents).toBe(0);
    expect(container).toHaveTextContent(/remaining:?\s*\$100\.00/i);
  });

  it("shows existing parts and keeps their other fields on an edit", async () => {
    const first = part(-7000, { id: "s1", envelope_id: "e1", payee: "Shop", note: "n", sort_order: 0 });
    const second = part(-3000, { id: "s2", transfer_account_id: "y", sort_order: 1 });
    const { state, user } = setup(-10000, [first, second]);
    expect(amount(1)).toHaveValue("70.00");
    expect(amount(2)).toHaveValue("30.00");
    expect(envelope(1)).toHaveValue("e1");

    await user.selectOptions(envelope(1), "e2");
    expect(state.parts).toEqual([{ ...first, envelope_id: "e2" }, second]);
    await user.selectOptions(envelope(1), "");
    expect(state.parts).toEqual([{ ...first, envelope_id: null }, second]);
    await user.clear(amount(2));
    await user.type(amount(2), "25");
    expect(state.parts[1]).toEqual({ ...second, amount_cents: -2500 });
  });

  it("removes the chosen part, down to no parts", async () => {
    const parts = [part(-5000, { id: "s1" }), part(-3000, { id: "s2" }), part(-2000, { id: "s3" })];
    const { state, container, user } = setup(-10000, parts);
    await user.click(button("Remove part 2"));
    expect(state.parts).toEqual([parts[0], parts[2]]);
    expect(amount(2)).toHaveValue("20.00");
    expect(container).toHaveTextContent(/remaining:?\s*\$30\.00/i);

    await user.click(button("Remove part 2"));
    await user.click(button("Remove part 1"));
    expect(state.parts).toEqual([]);
    expect(screen.queryByRole("textbox", { name: "Part 1 amount" })).not.toBeInTheDocument();
  });

  it("reads a leading minus as the sign opposite to amountCents", async () => {
    const { state, container, user } = setup(-5000, [part(0), part(0)]);
    await user.type(amount(1), "-");
    expect(amount(1)).toHaveValue("-");
    await user.type(amount(1), "10");
    expect(amount(1)).toHaveValue("-10");
    await user.type(amount(2), "60");
    expect(state.parts.map((p) => p.amount_cents)).toEqual([1000, -6000]);
    expect(container).toHaveTextContent(/remaining:?\s*\$0\.00/i);
  });

  it("counts an amountCents of 0 as an inflow", async () => {
    const { state, user } = setup(0, [part(0), part(0)]);
    await user.type(amount(1), "10");
    await user.type(amount(2), "-10");
    expect(state.parts.map((p) => p.amount_cents)).toEqual([1000, -1000]);
  });

  it.each([[-5000, 1000], [5000, -1000]])(
    "shows an opposite-sign part of %i with a minus and keeps its amount", async (total, cents) => {
      const { state, user } = setup(total, [part(cents)]);
      expect(amount(1)).toHaveValue("-10.00");
      await user.selectOptions(envelope(1), "e1");
      expect(state.parts).toEqual([part(cents, { envelope_id: "e1" })]);
    });

  it.each([["y", "Savings"], ["z", "Closed"]])(
    "names the transfer account %s of a part and keeps it on an envelope choice", async (id, name) => {
      const { state, user } = setup(-10000, [part(-7000), part(-3000, { transfer_account_id: id })]);
      expect(screen.getByText(`Transfer: ${name}`)).toBeInTheDocument();
      expect(screen.getAllByText(/Transfer:/)).toHaveLength(1);
      await user.selectOptions(envelope(2), "e1");
      expect(state.parts[1]).toEqual(part(-3000, { transfer_account_id: id, envelope_id: "e1" }));
    });

  it.each(["old", "card"])("offers the hidden envelope %s only to the part that has it", (id) => {
    setup(-10000, [part(-7000, { envelope_id: id }), part(-3000)]);
    const choices = (n) => [...envelope(n).options].map((o) => o.value).sort();
    expect(envelope(1)).toHaveValue(id);
    expect(choices(1)).toEqual(["", "e1", "e2", id].sort());
    expect(choices(2)).toEqual(["", "e1", "e2"]);
  });

  // R-143: the account of a transfer part that is not in the list.
  it("names an account that it does not know as unknown", () => {
    setup(-10000, [part(-10000, { transfer_account_id: "gone" })]);
    expect(screen.getByText("Transfer: unknown account")).toBeInTheDocument();
  });

  // R-143: the empty choice follows the sign of the transaction.
  it.each([[10000, "Income (no envelope)"], [-10000, "Unassigned"]])(
    "labels the empty envelope choice for a total of %i as %s", (total, text) => {
      setup(total, [part(0)]);
      expect(envelope(1).options[0]).toHaveTextContent(text);
      expect(envelope(1).options[0]).toHaveValue("");
    });

  it("leaves the splitError texts to the form", () => {
    const { container } = setup(-10000, [part(-6000)]);
    expect(container).not.toHaveTextContent("a split needs 2 to 100 parts");
    expect(container).not.toHaveTextContent("split amounts must add up to amount_cents");
  });
});
