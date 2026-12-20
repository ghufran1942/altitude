import React from "react";

const TABS = [["focus", "Focus"], ["track", "Track"], ["activity", "Activity"], ["goals", "Goals"],
  ["budget", "Budget"]];

/* Phone only: one tab per panel. */
export function TabBar({ C, font, tab, onTab }) {
  return (
    <nav aria-label="Sections" style={{ display: "flex", gap: 6, padding: "10px 16px", background: C.surface,
      borderBottom: `1px solid ${C.border}`, position: "sticky", top: 57, zIndex: 25 }}>
      {TABS.map(([k, label]) => (
        <button key={k} onClick={() => onTab(k)} aria-current={tab === k ? "page" : undefined}
          style={{ flex: 1, padding: "9px 2px", borderRadius: 9, fontFamily: font, fontWeight: 700,
            fontSize: 12, cursor: "pointer",
            border: `1px solid ${tab === k ? C.accent : C.border}`,
            background: tab === k ? C.accent : "transparent",
            color: tab === k ? C.accentInk : C.muted }}>
          {label}
        </button>
      ))}
    </nav>
  );
}
