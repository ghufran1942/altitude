/* Monthly allocations: the money assigned to each envelope in one month. */

/** Map each envelope id to its assigned cents. */
export function indexAllocations(rows) {
  return new Map(rows.map((row) => [row.envelope_id, row.amount_cents]));
}

/**
 * The amount an envelope bar is measured against: the limit, else the
 * allocation, else the baseline, else null. 0 is an amount; null and
 * undefined are not.
 */
export function barReference({ limitCents, allocationCents, baselineCents }) {
  if (limitCents != null) return { cents: limitCents, source: "limit" };
  if (allocationCents != null) return { cents: allocationCents, source: "assigned" };
  if (baselineCents != null) return { cents: baselineCents, source: "avg" };
  return null;
}
