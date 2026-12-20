import { useCallback, useEffect, useRef, useState } from "react";
import { loadCloud, loadLocal, saveCloud, saveLocal, subscribeCloud } from "../store.js";
import { DEFAULT_SETTINGS } from "../lib/constants.js";
import { seedHabits } from "../lib/habits.js";
import { DEFAULT_PRAYER } from "../lib/prayer/prayerTimes.js";
import { pruneFired } from "../lib/reminders.js";
import { migrateNodes, rollUp, seedNodes } from "../lib/tree.js";

const UNDO_LIMIT = 50;

/* The user's saved data, and everything that keeps it in step:

   - load: the cloud copy when signed in, else this device's copy;
   - save: 500 ms after the last change, to this device and the cloud;
   - sync: a change from another device replaces the state here;
   - undo/redo: snapshots of the tree, completions, habits and trackers.

   `onHydrate(saved)` runs after each load or remote change.
   `onHistoryJump()` runs after each undo or redo. */
export function useWorkspace(userId, { onHydrate, onHistoryJump } = {}) {
  const [loaded, setLoaded] = useState(false);
  const [dark, setDark] = useState(false);
  const [nodes, setNodes] = useState([]);
  const [sessions, setSessions] = useState([]);
  const [completions, setCompletions] = useState([]);
  const [distractions, setDistractions] = useState([]);
  const [settings, setSettings] = useState(DEFAULT_SETTINGS);
  const [activeTaskId, setActiveTaskId] = useState(null);
  const [reminded, setReminded] = useState({}); // {nodeId: 'soon'|'overdue'}
  const [habits, setHabits] = useState([]);
  const [habitLog, setHabitLog] = useState({}); // { "2026-03-10": { habitId: true } }
  const [demoHabits, setDemoHabits] = useState(false); // habitLog is invented, not real
  const [prayer, setPrayer] = useState(DEFAULT_PRAYER); // approximate location + method
  const [firedReminders, setFiredReminders] = useState({}); // "habit|reminder|day": true
  const [sinceItems, setSinceItems] = useState([]);
  const [sinceLog, setSinceLog] = useState({}); // { itemId: ["2026-07-01", ...] }

  const [undoStack, setUndoStack] = useState([]);
  const [redoStack, setRedoStack] = useState([]);

  const saveTimer = useRef(null);
  const suppressSave = useRef(false); // skip the save that a load or remote change triggers
  const callbacks = useRef({});
  callbacks.current = { onHydrate, onHistoryJump };

  const hydrate = useCallback((s) => {
    // rollUp on load reconciles older saves, where parents carried their own
    // independent done flag, with the new "done iff all children are done" rule
    setNodes(rollUp(migrateNodes(s?.nodes?.length ? s.nodes : seedNodes())));
    setSessions(s?.sessions || []);
    setCompletions(s?.completions || []);
    setDistractions(s?.distractions || []);
    setSettings({ ...DEFAULT_SETTINGS, ...(s?.settings || {}) });
    setActiveTaskId(s?.activeTaskId || null);
    setReminded(s?.reminded || {});
    setHabits(s?.habits?.length ? s.habits : seedHabits());
    setHabitLog(s?.habitLog || {});
    setDemoHabits(!!s?.demoHabits);
    setPrayer({ ...DEFAULT_PRAYER, ...(s?.prayer || {}) });
    setFiredReminders(pruneFired(s?.firedReminders || {}));
    setSinceItems(s?.sinceItems || []);
    setSinceLog(s?.sinceLog || {});
    setDark(!!s?.dark);
    callbacks.current.onHydrate?.(s);
  }, []);

  const serialize = useCallback(
    () => ({ nodes, sessions, completions, distractions, settings, activeTaskId, reminded, dark,
      habits, habitLog, demoHabits, prayer, firedReminders, sinceItems, sinceLog }),
    [nodes, sessions, completions, distractions, settings, activeTaskId, reminded, dark, habits,
      habitLog, demoHabits, prayer, firedReminders, sinceItems, sinceLog]
  );

  /* load: prefer cloud, fall back to local */
  useEffect(() => {
    let cancelled = false;
    (async () => {
      setLoaded(false);
      let initial = loadLocal();
      if (userId) {
        let cloud = null;
        let failed = false;
        try {
          cloud = await loadCloud(userId);
        } catch (e) {
          // Work from this device's copy, but never seed the cloud with it:
          // the account may hold newer data that could not be read.
          console.error("cloud load failed", e);
          failed = true;
        }
        if (cloud) initial = cloud;
        // Seed a new account from local data — but never carry demo history
        // into the cloud, or a first sign-in would pollute the real account.
        else if (initial && !failed) saveCloud(userId, initial.demoHabits ? { ...initial, habitLog: {}, demoHabits: false } : initial);
      }
      if (cancelled) return;
      hydrate(initial);
      suppressSave.current = true; // the hydrate above shouldn't trigger a write-back
      setLoaded(true);
    })();
    return () => { cancelled = true; };
  }, [userId, hydrate]);

  /* debounced save: local always, cloud when signed in */
  useEffect(() => {
    if (!loaded) return;
    if (suppressSave.current) { suppressSave.current = false; return; }
    clearTimeout(saveTimer.current);
    saveTimer.current = setTimeout(() => {
      const s = serialize();
      saveLocal(s);
      if (userId) saveCloud(userId, s);
    }, 500);
    return () => clearTimeout(saveTimer.current);
  }, [loaded, userId, serialize]);

  /* realtime: apply edits made on other devices */
  useEffect(() => {
    if (!userId) return;
    return subscribeCloud(userId, (remote) => {
      suppressSave.current = true;
      hydrate(remote);
    });
  }, [userId, hydrate]);

  /* ---------- undo ----------
     Snapshot before a change, never after. Expand/collapse and zoom are view
     state, so they do not go on the stack. */
  const current = () => ({ nodes, completions, habits, habitLog, demoHabits, sinceItems, sinceLog });
  const restore = (e) => {
    setNodes(e.nodes);
    setCompletions(e.completions);
    setHabits(e.habits);
    setHabitLog(e.habitLog);
    setDemoHabits(!!e.demoHabits);
    setSinceItems(e.sinceItems || []);
    setSinceLog(e.sinceLog || {});
    callbacks.current.onHistoryJump?.();
  };

  const snapshot = useCallback(
    (label) => {
      setUndoStack((s) => [...s.slice(-(UNDO_LIMIT - 1)), { nodes, completions, habits, habitLog, demoHabits, sinceItems, sinceLog, label }]);
      setRedoStack([]);
    },
    [nodes, completions, habits, habitLog, demoHabits, sinceItems, sinceLog]
  );
  function undo() {
    if (!undoStack.length) return;
    const prev = undoStack[undoStack.length - 1];
    setRedoStack((r) => [...r, { ...current(), label: prev.label }]);
    setUndoStack((s) => s.slice(0, -1));
    restore(prev);
  }
  function redo() {
    if (!redoStack.length) return;
    const next = redoStack[redoStack.length - 1];
    setUndoStack((s) => [...s.slice(-(UNDO_LIMIT - 1)), { ...current(), label: next.label }]);
    setRedoStack((r) => r.slice(0, -1));
    restore(next);
  }

  return {
    loaded,
    dark, setDark, nodes, setNodes, sessions, setSessions, completions, setCompletions,
    distractions, setDistractions, settings, setSettings, activeTaskId, setActiveTaskId,
    reminded, setReminded, habits, setHabits, habitLog, setHabitLog, demoHabits, setDemoHabits,
    prayer, setPrayer, firedReminders, setFiredReminders, sinceItems, setSinceItems,
    sinceLog, setSinceLog,
    snapshot, undo, redo,
    undoLabel: undoStack.length ? undoStack[undoStack.length - 1].label : null,
    canRedo: redoStack.length > 0,
  };
}
