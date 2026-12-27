import { sumCents } from "./money.js";

/* Split transactions: one transaction whose amount is divided into parts. */

const MIN_PARTS = 2;
const MAX_PARTS = 100;

/** The row that stands for one part of a split transaction. */
const partRow = (parent, part) => ({
  id: part.id,
  account_id: parent.account_id,
  date: parent.date,
  payee: parent.payee,
  amount_cents: part.amount_cents,
  envelope_id: part.envelope_id,
  transfer_account_id: part.transfer_account_id,
  kind: part.transfer_account_id ? "transfer" : parent.kind,
});

/** Replace each split transaction by one row per part; other rows pass unchanged. */
export function expandSplits(transactions) {
  return transactions.flatMap((t) => {
    if (!t.splits?.length) return [t];
    return t.splits.map((part) => partRow(t, part));
  });
}

/** The reason the server refuses these parts, or null when they are valid. */
export function splitError(amountCents, splits) {
  if (splits.length < MIN_PARTS || splits.length > MAX_PARTS) {
    return "a split needs 2 to 100 parts";
  }
  if (sumCents(splits.map((part) => part.amount_cents)) !== amountCents) {
    return "split amounts must add up to amount_cents";
  }
  return null;
}
