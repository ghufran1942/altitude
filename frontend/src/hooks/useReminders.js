import { useCallback, useEffect, useRef, useState } from "react";
import { cancelAllReminders, currentNotifState, ensureChannel, fireNotification, isNative,
  requestNotifPermission, scheduleReminders } from "../notifications.js";
import { deadlineState, fmtDeadline } from "../lib/dates.js";
import { dueNow, pruneFired, upcomingFires } from "../lib/reminders.js";

/* Permission for system notifications. */
export function useNotifPermission() {
  const [notifState, setNotifState] = useState(currentNotifState());
  const enableReminders = useCallback(async () => {
    const p = await requestNotifPermission();
    setNotifState(p);
    if (p === "granted") {
      ensureChannel();
      fireNotification("Altitude", "Reminders are on.");
    }
  }, []);
  return { notifState, enableReminders };
}

/* Deadline reminders: every 30 s, a toast and a notification for each open
   item that became due soon (24 h) or overdue. ws.reminded records what was
   already shown, so each state fires once. */
export function useDeadlineReminders(ws, pushToast) {
  const { nodes, reminded, setReminded } = ws;
  const nodesRef = useRef(nodes);
  const remindedRef = useRef(reminded);
  useEffect(() => { nodesRef.current = nodes; }, [nodes]);
  useEffect(() => { remindedRef.current = reminded; }, [reminded]);

  const fireReminder = useCallback(
    (n, st) => {
      const title = st === "overdue" ? `Overdue: ${n.title}` : `Due soon: ${n.title}`;
      pushToast({ kind: st === "overdue" ? "danger" : "amber", title, body: fmtDeadline(n.deadline) });
      fireNotification("Altitude — " + title, fmtDeadline(n.deadline));
    },
    [pushToast]
  );

  useEffect(() => {
    const check = () => {
      const ns = nodesRef.current;
      const rem = { ...remindedRef.current };
      let changed = false;
      const fires = [];
      ns.forEach((n) => {
        if (!n.deadline || n.done) return;
        const st = deadlineState(n.deadline);
        if (st === "overdue" && rem[n.id] !== "overdue") { rem[n.id] = "overdue"; changed = true; fires.push([n, st]); }
        else if (st === "soon" && !rem[n.id]) { rem[n.id] = "soon"; changed = true; fires.push([n, st]); }
      });
      if (changed) { setReminded(rem); fires.forEach(([n, st]) => fireReminder(n, st)); }
    };
    check();
    const iv = setInterval(check, 30000);
    return () => clearInterval(iv);
  }, [fireReminder, setReminded]);
}

/* Habit reminders.

   Two delivery paths, because they have different limits. A native build
   hands the whole schedule to the OS up front, so a reminder arrives with
   the app closed. The web cannot do that for a closed tab, so it checks on
   a timer while open and shows whatever came due since the last look. */
export function useHabitReminders(ws, habitLoc, pushToast) {
  const { loaded, habits, habitLog, firedReminders, setFiredReminders } = ws;
  const firedRef = useRef(firedReminders);
  useEffect(() => { firedRef.current = firedReminders; }, [firedReminders]);

  // Hand the next few days to the OS. Re-runs whenever anything that moves a
  // reminder changes — including ticking a habit off, which drops its nudges.
  useEffect(() => {
    if (!loaded || !isNative()) return;
    const fires = upcomingFires(habits, habitLog, habitLoc, new Date(), 3);
    if (!fires.length) { cancelAllReminders(); return; }
    const t = setTimeout(() => scheduleReminders(fires), 400); // let rapid edits settle
    return () => clearTimeout(t);
  }, [habits, habitLog, habitLoc, loaded]);

  // Web path: poll for anything that came due and hasn't been shown yet.
  useEffect(() => {
    if (!loaded || isNative()) return;
    const check = () => {
      const hits = dueNow(habits, habitLog, habitLoc, firedRef.current, new Date());
      if (!hits.length) return;
      const mark = {};
      hits.forEach((h) => {
        mark[h.key] = true;
        pushToast({ kind: "amber", title: h.title, body: h.body });
        fireNotification(h.title, h.body);
      });
      setFiredReminders((f) => pruneFired({ ...f, ...mark }));
    };
    check();
    const iv = setInterval(check, 30000);
    // A laptop waking from sleep should catch up immediately, not up to 30s later.
    const onWake = () => check();
    document.addEventListener("visibilitychange", onWake);
    return () => { clearInterval(iv); document.removeEventListener("visibilitychange", onWake); };
  }, [habits, habitLog, habitLoc, loaded, pushToast, setFiredReminders]);
}

/* The current time, updated each minute, so "next up" and the missed-time
   highlight stay correct. */
export function useMinuteClock() {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const iv = setInterval(() => setNow(new Date()), 60000);
    return () => clearInterval(iv);
  }, []);
  return now;
}
