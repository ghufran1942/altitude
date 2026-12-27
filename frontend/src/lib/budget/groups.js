/* Category groups: the headings of the envelope list. */

/** Display order. Dates are parsed: their text length varies with the fraction. */
const byDisplayOrder = (a, b) =>
  a.sort_order - b.sort_order || Date.parse(a.created_at) - Date.parse(b.created_at);

/**
 * Put envelope rows under their category groups, in display order. Rows whose
 * group is absent or unknown come last, under a null group. Groups with no
 * rows are left out, and rows keep their order.
 */
export function groupEnvelopeRows(rows, groups) {
  const known = new Set(groups.map((g) => g.id));
  const sections = [...groups].sort(byDisplayOrder).map((g) => ({
    group: { id: g.id, name: g.name },
    rows: rows.filter((r) => r.envelope.group_id === g.id),
  }));
  const other = { group: null, rows: rows.filter((r) => !known.has(r.envelope.group_id)) };
  return [...sections, other].filter((section) => section.rows.length > 0);
}
