import React, { useState } from "react";
import { centsToInput, money, parseMoney, sumCents } from "../../lib/budget/money.js";
import { fieldStyle, smallBtn } from "./formStyles.js";

/** A part that the user has not filled in yet. */
export const EMPTY_PART = { amount_cents: 0, envelope_id: null, transfer_account_id: null };

/* Amounts are typed without a sign and take the sign of the whole transaction
   (`sign`, 1 or -1). A leading minus means the opposite sign. */

/** Typed text → signed cents; text without a number counts as 0 (never -0). */
const textToCents = (text, sign) => (parseMoney(text) ?? 0) * sign || 0;

/** Signed cents → field text; 0 leaves the field empty. */
function centsToText(cents, sign) {
  if (!cents) return "";
  return `${cents * sign < 0 ? "-" : ""}${centsToInput(cents)}`;
}

/** Edits the parts of a split transaction. The parts live in `value`. */
export default function SplitEditor({ C, font, amountCents, envelopes, accounts, value, onChange }) {
  // What the user typed per part, so that "-" or "60." survives a render.
  const [typed, setTyped] = useState([]);
  const sign = amountCents < 0 ? -1 : 1;
  const remaining = amountCents - sumCents(value.map((part) => part.amount_cents));
  const f = fieldStyle(C, font);
  const btn = smallBtn(C, font);

  // Typed text is shown only while it still means the stored amount.
  const fieldText = (part, i) => {
    const text = typed[i];
    if (text != null && textToCents(text, sign) === part.amount_cents) return text;
    return centsToText(part.amount_cents, sign);
  };
  const choices = (part) => envelopes.filter((e) =>
    e.id === part.envelope_id || (!e.archived && e.kind !== "payment"));
  const accountName = (id) => accounts.find((a) => a.id === id)?.name ?? "unknown account";

  const update = (i, patch) =>
    onChange(value.map((part, j) => (j === i ? { ...part, ...patch } : part)));
  const typeAmount = (i, text) => {
    setTyped(value.map((_, j) => (j === i ? text : typed[j])));
    update(i, { amount_cents: textToCents(text, sign) });
  };
  const add = () => onChange([...value, EMPTY_PART]);
  const remove = (i) => {
    setTyped(value.map((_, j) => typed[j]).filter((_, j) => j !== i));
    onChange(value.filter((_, j) => j !== i));
  };

  return (
    <div style={{ marginBottom: 12 }}>
      {value.map((part, i) => (
        <div key={i} style={{ marginBottom: 8 }}>
          <div style={{ display: "flex", gap: 6 }}>
            <input value={fieldText(part, i)} onChange={(e) => typeAmount(i, e.target.value)}
              aria-label={`Part ${i + 1} amount`} placeholder="0.00" inputMode="decimal"
              style={{ ...f, width: 92, textAlign: "right" }} />
            <select value={part.envelope_id || ""} aria-label={`Part ${i + 1} envelope`}
              onChange={(e) => update(i, { envelope_id: e.target.value || null })}
              style={{ ...f, flex: 1, minWidth: 0 }}>
              <option value="">{sign > 0 ? "Income (no envelope)" : "Unassigned"}</option>
              {choices(part).map((e) => <option key={e.id} value={e.id}>{e.icon} {e.name}</option>)}
            </select>
            <button onClick={() => remove(i)} aria-label={`Remove part ${i + 1}`} style={btn}>Remove</button>
          </div>
          {part.transfer_account_id && (
            <div style={{ fontSize: 12, color: C.muted, marginTop: 4 }}>
              {`Transfer: ${accountName(part.transfer_account_id)}`}
            </div>
          )}
        </div>
      ))}
      <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
        <button onClick={add} style={btn}>Add part</button>
        <span style={{ fontSize: 12, color: remaining === 0 ? C.muted : C.danger }}>
          {`Remaining: ${money(remaining * sign)}`}
        </span>
      </div>
    </div>
  );
}
