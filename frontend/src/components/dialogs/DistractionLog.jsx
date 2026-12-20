import React from "react";
import { Modal } from "../Modal.jsx";

/* Thoughts parked during a session, newest first. */
export function DistractionLog({ C, distractions, onChange, onClose }) {
  return (
    <Modal C={C} title="Distraction log" onClose={onClose}>
      {distractions.length === 0 ? (
        <div style={{ color: C.muted, fontSize: 14 }}>
          Empty — that's a good sign. Press D during a session to park a stray thought here.
        </div>
      ) : (
        <>
          <div style={{ fontSize: 13, color: C.muted, marginBottom: 12 }}>
            Review these after your session or at end of day. Nothing was lost; nothing derailed you.
          </div>
          <div style={{ display: "flex", flexDirection: "column", gap: 8, maxHeight: 320, overflowY: "auto" }}>
            {distractions.map((d) => (
              <div key={d.id} style={{ display: "flex", gap: 10, alignItems: "baseline", fontSize: 14,
                borderBottom: `1px solid ${C.border}`, paddingBottom: 8 }}>
                <span style={{ fontSize: 12, color: C.muted, whiteSpace: "nowrap" }}>
                  {new Date(d.ts).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" })}
                </span>
                <span style={{ flex: 1 }}>{d.text}</span>
                <button className="btn icon" onClick={() => onChange(distractions.filter((y) => y.id !== d.id))}>done</button>
              </div>
            ))}
          </div>
          <button className="btn" style={{ marginTop: 12 }} onClick={() => onChange([])}>Clear all</button>
        </>
      )}
    </Modal>
  );
}
