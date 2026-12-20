import { useMemo, useState } from "react";
import { shiftKey, todayKey } from "../lib/dates.js";
import { attachPrayerHabits, demoHabitLog, doneOn, nextMark, streakFrom, trackingMode } from "../lib/habits.js";
import { addReset, removeReset } from "../lib/since.js";

/* Changes to habits and Since counters. Each one can be undone. ws is the
   object from useWorkspace. */
export function useTracking(ws) {
  const { habits, setHabits, habitLog, setHabitLog, setDemoHabits, setSinceLog, snapshot } = ws;
  const [habitDate, setHabitDate] = useState(todayKey()); // which day the habit list edits

  // A day counts toward the streak only if something was actually done on it —
  // a day where every prayer is marked missed is a logged day, not a kept one.
  const habitStreak = useMemo(
    () => streakFrom(new Set(Object.keys(habitLog).filter((k) =>
      habits.some((h) => doneOn(habitLog, k, h.id))))),
    [habitLog, habits]
  );

  function toggleHabit(habitId, dateKey) {
    snapshot("habit");
    const mode = trackingMode(habits.find((h) => h.id === habitId));
    setHabitLog((log) => {
      const day = { ...(log[dateKey] || {}) };
      // Plain habits toggle; prayer-style ones cycle on time → delayed → missed → clear.
      const next = nextMark(day[habitId] ?? null, mode);
      if (next === null) delete day[habitId]; else day[habitId] = next;
      const out = { ...log };
      // drop the day entirely when it empties, so the log doesn't fill with {}
      if (Object.keys(day).length) out[dateKey] = day; else delete out[dateKey];
      return out;
    });
  }

  function shiftHabitDate(delta) {
    setHabitDate((k) => {
      const next = shiftKey(k, delta);
      return next > todayKey() ? k : next; // no stepping into the future
    });
  }

  return {
    habitDate, habitStreak, toggleHabit, shiftHabitDate,
    setHabits: (next) => { snapshot("habits"); setHabits(next); },
    loadDemoHabits: () => { snapshot("demo data"); setHabitLog(demoHabitLog(habits)); setDemoHabits(true); },
    clearHabitHistory: () => { snapshot("clear habits"); setHabitLog({}); setDemoHabits(false); },
    addPrayerHabits: () => { snapshot("prayer habits"); setHabits((hs) => attachPrayerHabits(hs)); },
    resetSince: (id, dateKey) => { snapshot("reset counter"); setSinceLog((log) => addReset(log, id, dateKey)); },
    removeSinceReset: (id, dateKey) => { snapshot("remove reset"); setSinceLog((log) => removeReset(log, id, dateKey)); },
  };
}
