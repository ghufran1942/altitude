import React, { useState } from "react";
import { Modal } from "../Modal.jsx";

const FIELDS = [
  ["work", "Focus length (min)"],
  ["short", "Short break (min)"],
  ["long", "Long break (min)"],
  ["cyclesToLong", "Focus sessions before long break"],
];
const MIN = 1;
const MAX = 180;

/* A whole number from MIN to MAX. The field keeps what the user types, so it
   can be empty for a moment; each valid number applies at once. On leaving
   the field, an empty or out-of-range value changes to the nearest valid one. */
function MinutesField({ C, font, value, onChange }) {
  const [text, setText] = useState(String(value));
  const clamp = (n) => Math.min(MAX, Math.max(MIN, n));

  return (
    <input type="number" inputMode="numeric" min={MIN} max={MAX} value={text}
      onChange={(e) => {
        setText(e.target.value);
        const n = parseInt(e.target.value, 10);
        if (Number.isFinite(n) && n >= MIN) onChange(clamp(n));
      }}
      onBlur={() => {
        const n = parseInt(text, 10);
        const v = Number.isFinite(n) ? clamp(n) : value;
        setText(String(v));
        if (v !== value) onChange(v);
      }}
      style={{ width: 80, padding: "6px 8px", borderRadius: 8, border: `1px solid ${C.border}`, background: C.bg, color: C.ink, fontFamily: font }} />
  );
}

/* Session lengths and the number of focus sessions before a long break.
   onChange(key, value) */
export function TimerSettings({ C, font, settings, onChange, onClose }) {
  return (
    <Modal C={C} title="Timer settings" onClose={onClose}>
      {FIELDS.map(([k, label]) => (
        <label key={k} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: 14, marginBottom: 12 }}>
          {label}
          <MinutesField C={C} font={font} value={settings[k]} onChange={(v) => onChange(k, v)} />
        </label>
      ))}
    </Modal>
  );
}
