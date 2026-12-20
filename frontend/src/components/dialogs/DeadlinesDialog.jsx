import React from "react";
import { Modal } from "../Modal.jsx";
import { deadlineState, fmtDeadline } from "../../lib/dates.js";

/* Open items with a deadline, soonest first, and how many are late or due soon. */
export function upcomingDeadlines(nodes) {
  const items = nodes
    .filter((n) => n.deadline && !n.done)
    .sort((a, b) => new Date(a.deadline) - new Date(b.deadline));
  return {
    items,
    overdue: items.filter((n) => deadlineState(n.deadline) === "overdue").length,
    soon: items.filter((n) => deadlineState(n.deadline) === "soon").length,
  };
}

export function DeadlinesDialog({ C, deadlineItems, notifState, enableReminders, onGo, onDone, onClose }) {
  return (
    <Modal C={C} title="Deadlines" onClose={onClose}>
      <div style={{ display: "flex", alignItems: "center", gap: 10, marginBottom: 14, flexWrap: "wrap" }}>
        <div style={{ fontSize: 13, color: C.muted, flex: 1 }}>
          {notifState === "granted"
            ? "Desktop reminders are on. You'll also see in-app alerts here."
            : notifState === "unsupported"
            ? "Desktop notifications aren't available here, but in-app reminders still fire."
            : "Turn on desktop reminders, or rely on the in-app alerts."}
        </div>
        {notifState !== "granted" && notifState !== "unsupported" && (
          <button className="btn primary" onClick={enableReminders}>Enable reminders</button>
        )}
      </div>
      {deadlineItems.length === 0 ? (
        <div style={{ color: C.muted, fontSize: 14 }}>Nothing scheduled. Open a row's ⋯ menu → “Set deadline”.</div>
      ) : (
        <div style={{ display: "flex", flexDirection: "column", gap: 8, maxHeight: 360, overflowY: "auto" }}>
          {deadlineItems.map((n) => {
            const st = deadlineState(n.deadline);
            const col = st === "overdue" ? C.danger : st === "soon" ? C.amber : C.muted;
            return (
              <div key={n.id} style={{ display: "flex", gap: 10, alignItems: "center", fontSize: 14,
                border: `1px solid ${C.border}`, borderLeft: `3px solid ${col}`, borderRadius: 8, padding: "8px 12px" }}>
                <div style={{ flex: 1 }}>
                  <div style={{ fontWeight: 600 }}>{n.title}</div>
                  <div style={{ fontSize: 12, color: col }}>
                    {st === "overdue" ? "Overdue · " : st === "soon" ? "Due soon · " : ""}{fmtDeadline(n.deadline)}
                  </div>
                </div>
                <button className="btn icon" onClick={() => { onGo(n); onClose(); }}>go</button>
                <button className="btn icon" onClick={() => onDone(n)}>done</button>
              </div>
            );
          })}
        </div>
      )}
    </Modal>
  );
}
