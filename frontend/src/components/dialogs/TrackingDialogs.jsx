import React from "react";
import { Modal } from "../Modal.jsx";
import { HabitManager } from "../habits/HabitManager.jsx";
import { PrayerSettings } from "../habits/PrayerSettings.jsx";
import { SinceManager } from "../since/SinceManager.jsx";
import { hasPrayerHabit } from "../../lib/habits.js";

/* Dialogs to edit habits, prayer times and Since counters. tracking is the
   object from useTracking; onOpen(name) moves to another dialog. */

export function HabitManagerDialog({ C, font, habits, habitLog, demoHabits, prayer, notifState,
  enableReminders, allowDemo, loc, tracking, onOpen, onClose }) {
  return (
    <Modal C={C} title="Edit habits" onClose={onClose}>
      {notifState !== "granted" && notifState !== "unsupported" && habits.some((h) => h.reminders?.length) && (
        <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap", marginBottom: 14,
          padding: "9px 11px", borderRadius: 8, border: `1px solid ${C.amber}`, background: C.bg }}>
          <span style={{ fontSize: 12, color: C.muted, flex: 1, minWidth: 180 }}>
            Reminders are set, but notifications are off — you'll only see them inside Altitude.
          </span>
          <button style={{ fontFamily: font, fontSize: 12, fontWeight: 600, cursor: "pointer",
            padding: "5px 10px", borderRadius: 8, border: `1px solid ${C.amber}`,
            background: "transparent", color: C.amber }} onClick={enableReminders}>Turn on</button>
        </div>
      )}
      <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 12, flexWrap: "wrap" }}>
        <button style={{ fontFamily: font, fontSize: 12, fontWeight: 600, cursor: "pointer",
          padding: "5px 10px", borderRadius: 8, border: `1px solid ${C.border}`,
          background: C.surface, color: C.muted }}
          onClick={() => onOpen("prayer")}>
          🕌 Prayer times{prayer.label ? ` · ${prayer.label}` : " · set location"}
        </button>
      </div>
      <HabitManager C={C} font={font} habits={habits}
        onChange={tracking.setHabits}
        onLoadDemo={tracking.loadDemoHabits} onClearHistory={tracking.clearHabitHistory}
        hasHistory={Object.keys(habitLog).length > 0}
        allowDemo={allowDemo} isDemo={demoHabits} loc={loc}
        onNeedLocation={() => onOpen("prayer")} />
    </Modal>
  );
}

export function PrayerDialog({ C, font, prayer, habits, tracking, onChange, onOpen, onClose }) {
  return (
    <Modal C={C} title="Prayer times" onClose={onClose}>
      <PrayerSettings C={C} font={font} prayer={prayer}
        onChange={onChange}
        hasPrayerHabits={hasPrayerHabit(habits)}
        onAddPrayerHabits={() => { tracking.addPrayerHabits(); onOpen("habits"); }} />
    </Modal>
  );
}

export function SinceManagerDialog({ C, font, sinceItems, sinceLog, tracking, onArm, onChange, onClose }) {
  return (
    <Modal C={C} title="Edit trackers" onClose={onClose}>
      <SinceManager C={C} font={font} items={sinceItems} log={sinceLog}
        onChange={onChange}
        onAddReset={(id, k) => { tracking.resetSince(id, k); onArm(null); }}
        onRemoveReset={tracking.removeSinceReset} />
    </Modal>
  );
}
