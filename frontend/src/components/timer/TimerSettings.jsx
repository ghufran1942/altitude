import React from "react";
import { Modal } from "../Modal.jsx";

/* Session lengths and the number of focus sessions before a long break.
   onChange(key, value) */
export function TimerSettings({ C, font, settings, onChange, onClose }) {
  return (
    <Modal C={C} title="Timer settings" onClose={onClose}>
      {[["work", "Focus length (min)"], ["short", "Short break (min)"], ["long", "Long break (min)"], ["cyclesToLong", "Focus sessions before long break"]].map(
        ([k, label]) => (
          <label key={k} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: 14, marginBottom: 12 }}>
            {label}
            <input type="number" min="1" max="180" value={settings[k]}
              onChange={(e) => {
                const v = Math.max(1, parseInt(e.target.value) || 1);
                onChange(k, v);
              }}
              style={{ width: 80, padding: "6px 8px", borderRadius: 8, border: `1px solid ${C.border}`, background: C.bg, color: C.ink, fontFamily: font }} />
          </label>
        )
      )}
    </Modal>
  );
}
