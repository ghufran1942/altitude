import React, { useState, useEffect, useRef, useMemo, useCallback } from "react";
import { cloudEnabled, getSession, onAuthChange, signOut as apiSignOut } from "./api.js";
import { cancelAllReminders, currentNotifState, ensureChannel, fireNotification, isNative,
  requestNotifPermission, scheduleReminders } from "./notifications.js";
import Auth from "./Auth.jsx";
import { Heatmap } from "./components/Heatmap.jsx";
import { Modal } from "./components/Modal.jsx";
import { StatsView } from "./components/StatsView.jsx";
import { HabitAnalytics } from "./components/habits/HabitAnalytics.jsx";
import { HabitManager } from "./components/habits/HabitManager.jsx";
import { PrayerSettings } from "./components/habits/PrayerSettings.jsx";
import { addReset, removeReset } from "./lib/since.js";
import { HabitsToday } from "./components/habits/HabitsToday.jsx";
import { SinceManager } from "./components/since/SinceManager.jsx";
import { SinceTracker } from "./components/since/SinceTracker.jsx";
import { BudgetView } from "./components/budget/BudgetView.jsx";
import { DEFAULT_SETTINGS, QUOTES } from "./lib/constants.js";
import { daysAgoKey, deadlineState, fmtDeadline, shiftKey, todayKey } from "./lib/dates.js";
import { attachPrayerHabits, demoHabitLog, doneOn, hasPrayerHabit, nextMark, streakFrom,
  trackingMode } from "./lib/habits.js";
import { dueNow, pruneFired, upcomingFires } from "./lib/reminders.js";
import { prayerLoc } from "./lib/prayer/prayerTimes.js";
import { uid } from "./lib/util.js";
import { useOutsideClick } from "./hooks/useOutsideClick.js";
import { useTimer } from "./hooks/useTimer.js";
import { useToasts } from "./hooks/useToasts.js";
import { useViewport } from "./hooks/useViewport.js";
import { useWorkspace } from "./hooks/useWorkspace.js";
import { usePlan } from "./hooks/usePlan.js";
import { PlanPanel } from "./components/plan/PlanPanel.jsx";
import { fonts, palettes, themeFor, themeVars } from "./theme/tokens.js";

/* ============================================================
   Root — auth gate. Decides between the sign-in screen, local-only
   mode, and the signed-in synced app.
   ============================================================ */
export default function Root() {
  const [mode, setMode] = useState("loading"); // loading | auth | local | app
  const [session, setSession] = useState(null);

  useEffect(() => {
    if (!cloudEnabled) { setMode("local"); return; }
    const current = getSession();
    setSession(current);
    setMode(current ? "app" : "auth");
    // A token refresh also fires this: keep the mode unless the session ended.
    return onAuthChange((s) => {
      setSession(s);
      setMode((m) => (s ? (m === "local" ? m : "app") : m === "local" ? m : "auth"));
    });
  }, []);

  async function signOut() {
    if (cloudEnabled) await apiSignOut();
    setMode("auth");
  }

  if (mode === "loading")
    return (
      <div style={{ minHeight: "100vh", background: palettes.dark.bg, color: palettes.dark.muted,
        fontFamily: fonts.body, display: "flex", alignItems: "center", justifyContent: "center" }}>
        Loading…
      </div>
    );
  if (mode === "auth") return <Auth onLocal={() => setMode("local")} />;

  const userId = mode === "app" ? session?.user?.id ?? null : null;
  return (
    <AltitudeApp
      userId={userId}
      syncOn={mode === "app" && cloudEnabled}
      accountEmail={session?.user?.email}
      onSignOut={signOut}
      onGoOnline={() => setMode("auth")}
    />
  );
}

export function AltitudeApp({ userId = null, syncOn = false, accountEmail, onSignOut, onGoOnline }) {
  const setRemainingRef = useRef(null); // hydrate sets the focus length; the timer comes later
  const ws = useWorkspace(userId, {
    onHydrate: (s) => setRemainingRef.current((s?.settings?.work || DEFAULT_SETTINGS.work) * 60),
    onHistoryJump: () => plan.setEditingId(null), // plan is set below, before any undo can run
  });
  const { loaded, dark, setDark, nodes, sessions, setSessions, completions, setCompletions,
    distractions, setDistractions, settings, setSettings, activeTaskId, setActiveTaskId,
    reminded, setReminded, habits, setHabits, habitLog, setHabitLog, demoHabits, setDemoHabits,
    prayer, setPrayer, firedReminders, setFiredReminders, sinceItems, setSinceItems, sinceLog,
    setSinceLog, snapshot, undo, redo } = ws;
  const plan = usePlan(ws);
  const { setFocusId, nodeById, zoomOut, toggleDone } = plan;


  const [quoteIdx, setQuoteIdx] = useState(() => Math.floor(Math.random() * QUOTES.length));

  // modals / menus


  const [showLog, setShowLog] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [showStats, setShowStats] = useState(false);
  const [showDeadlines, setShowDeadlines] = useState(false);

  // reminders
  const [notifState, setNotifState] = useState(currentNotifState());

  const { isPhone, isNarrow } = useViewport();
  const { toasts, pushToast, dismissToast } = useToasts();
  const [mobileTab, setMobileTab] = useState("focus"); // focus | track | activity | goals | budget
  const [headerMenuOpen, setHeaderMenuOpen] = useState(false);

  const [habitDate, setHabitDate] = useState(todayKey()); // which day the habit list edits
  const [activityView, setActivityView] = useState("focus"); // focus | habits
  const [trackView, setTrackView] = useState("habits");        // habits | since
  const [showHabitManager, setShowHabitManager] = useState(false);
  const [showPrayerSettings, setShowPrayerSettings] = useState(false);
  // Ticks each minute so "next up" and the missed-time highlight stay honest.
  const [now, setNow] = useState(() => new Date());
  const [showSinceManager, setShowSinceManager] = useState(false);
  const [armedReset, setArmedReset] = useState(null); // reset is two-step: arm, then confirm

  const distractRef = useRef(null);
  const addRef = useRef(null);
  const nodesRef = useRef(nodes);
  const remindedRef = useRef(reminded);
  useEffect(() => { nodesRef.current = nodes; }, [nodes]);
  useEffect(() => { remindedRef.current = reminded; }, [reminded]);

  /* ---------- page background follows theme ---------- */
  useEffect(() => {
    document.body.style.background = themeFor(dark).bg;
  }, [dark]);


  /* ---------- timer ---------- */
  const timer = useTimer(settings, {
    onFocusDone: () => {
      setSessions((s) => [...s, { ts: Date.now(), dateKey: todayKey(), taskId: activeTaskId, minutes: settings.work }]);
      setCompletions((c) => [...c, todayKey()]);
    },
    onBreakDone: () => setQuoteIdx((i) => (i + 1) % QUOTES.length),
  });
  setRemainingRef.current = timer.setRemaining;

  /* ---------- streaks ---------- */
  const streak = useMemo(() => streakFrom(new Set(completions)), [completions]);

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

  function loadDemoHabits() {
    snapshot("demo data");
    setHabitLog(demoHabitLog(habits));
    setDemoHabits(true);
  }
  function resetSince(id, dateKey) {
    snapshot("reset counter");
    setSinceLog((log) => addReset(log, id, dateKey));
    setArmedReset(null);
  }
  function removeSinceReset(id, dateKey) {
    snapshot("remove reset");
    setSinceLog((log) => removeReset(log, id, dateKey));
  }

  function clearHabitHistory() {
    snapshot("clear habits");
    setHabitLog({});
    setDemoHabits(false);
  }

  const pomToday = sessions.filter((s) => s.dateKey === todayKey()).length;
  const pomWeek = useMemo(() => {
    const keys = new Set(Array.from({ length: 7 }, (_, i) => daysAgoKey(i)));
    return sessions.filter((s) => keys.has(s.dateKey)).length;
  }, [sessions]);

  /* ---------- reminders ---------- */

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
  }, [fireReminder]);

  async function enableReminders() {
    const p = await requestNotifPermission();
    setNotifState(p);
    if (p === "granted") {
      ensureChannel();
      fireNotification("Altitude", "Reminders are on.");
    }
  }

  /* ---------- habit reminders ----------

     Two delivery paths, because they have genuinely different limits. A native
     build hands the whole schedule to the OS up front, so a reminder arrives
     with the app closed. The web can't do that for a closed tab, so it checks
     on a timer while open and shows whatever came due since the last look. */

  useEffect(() => {
    const iv = setInterval(() => setNow(new Date()), 60000);
    return () => clearInterval(iv);
  }, []);

  const habitLoc = useMemo(() => prayerLoc(prayer), [prayer]);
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
  }, [habits, habitLog, habitLoc, loaded, pushToast]);

  function addPrayerHabits() {
    snapshot("prayer habits");
    setHabits((hs) => attachPrayerHabits(hs));
  }

  const deadlineItems = useMemo(
    () =>
      nodes
        .filter((n) => n.deadline && !n.done)
        .sort((a, b) => new Date(a.deadline) - new Date(b.deadline)),
    [nodes]
  );
  const overdueCount = deadlineItems.filter((n) => deadlineState(n.deadline) === "overdue").length;
  const soonCount = deadlineItems.filter((n) => deadlineState(n.deadline) === "soon").length;

  /* ---------- keyboard ---------- */
  const keys = useRef({});
  keys.current = { toggleTimer: timer.toggle, zoomOut, undo, redo };
  useEffect(() => {
    function onKey(e) {
      const mod = e.metaKey || e.ctrlKey;
      if (mod && (e.key === "z" || e.key === "Z")) {
        // inside a text field the browser's own text undo is the right behaviour
        const t = document.activeElement?.tagName;
        if (t === "INPUT" || t === "TEXTAREA") return;
        e.preventDefault();
        e.shiftKey ? keys.current.redo() : keys.current.undo();
        return;
      }
      const tag = document.activeElement?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA") return;
      if (mod) return;
      if (e.code === "Space") { e.preventDefault(); keys.current.toggleTimer(); }
      else if (e.key === "d") { e.preventDefault(); distractRef.current?.focus(); }
      else if (e.key === "n") { e.preventDefault(); addRef.current?.focus(); }
      else if (e.key === "Escape") { keys.current.zoomOut(); } // the only way back up, now that the breadcrumb is gone
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);


  const closeHeaderMenu = useCallback(() => setHeaderMenuOpen(false), []);
  useOutsideClick(headerMenuOpen, closeHeaderMenu);

  /* ---------- distraction ---------- */
  const [distractText, setDistractText] = useState("");
  function logDistraction() {
    const t = distractText.trim();
    if (!t) return;
    setDistractions((d) => [{ id: uid(), ts: Date.now(), text: t }, ...d]);
    setDistractText("");
  }

  /* ---------- derived ---------- */
  const activeTask = activeTaskId ? nodeById.get(activeTaskId) : null;

  if (!loaded)
    return (
      <div style={{ fontFamily: fonts.body, padding: 40, color: palettes.light.muted }}>
        Loading your workspace…
      </div>
    );

  const C = themeFor(dark);
  const font = fonts.body;
  const display = fonts.display;

  // The header action buttons — inline on desktop, stacked in the hamburger on phone.
  const closeMenu = () => setHeaderMenuOpen(false);
  // one control, rendered inside whichever panel is showing
  const trackSwitch = (
    <div style={{ display: "flex", gap: 4 }}>
      {[["habits", "Habits"], ["since", "Since"]].map(([k, label]) => (
        <button key={k} onClick={() => { setTrackView(k); setArmedReset(null); }}
          className="btn icon" style={{ fontWeight: 600,
            border: `1px solid ${trackView === k ? C.accent : C.border}`,
            background: trackView === k ? C.accent : "transparent",
            color: trackView === k ? C.accentInk : C.muted }}>{label}</button>
      ))}
    </div>
  );

  const headerActions = (
    <>
      <button className="btn icon" style={{ ...(overdueCount ? { borderColor: C.danger, color: C.danger } : soonCount ? { borderColor: C.amber, color: C.amber } : {}) }}
        onClick={() => { setShowDeadlines(true); closeMenu(); }}>
        Deadlines{overdueCount ? ` · ${overdueCount} overdue` : soonCount ? ` · ${soonCount} soon` : ""}
      </button>
      <button className="btn icon" onClick={() => { setShowPrayerSettings(true); closeMenu(); }}>
        Prayer times{prayer.label ? ` · ${prayer.label}` : ""}
      </button>
      <button className="btn icon" onClick={() => { setShowStats(true); closeMenu(); }}>Stats</button>
      <button className="btn icon" onClick={() => { setShowLog(true); closeMenu(); }}>
        Distraction log{distractions.length ? ` (${distractions.length})` : ""}
      </button>
      <button className="btn icon" onClick={() => { setShowSettings(true); closeMenu(); }}>Timer settings</button>
      <button className="btn icon" onClick={() => { setDark((d) => !d); closeMenu(); }}>{dark ? "Light" : "Dark"}</button>
      {syncOn ? (
        <span title={accountEmail ? `Synced · ${accountEmail}` : "Synced across your devices"}
          style={{ display: "inline-flex", alignItems: "center", justifyContent: "center", gap: 6, fontSize: 12, fontWeight: 600, color: C.accent,
            border: `1px solid ${C.accent}`, borderRadius: 999, padding: "5px 10px" }}>
          <span style={{ width: 7, height: 7, borderRadius: 999, background: C.accent }} /> Synced
        </span>
      ) : (
        <span title="Data is stored on this device only"
          style={{ fontSize: 12, color: C.muted, border: `1px solid ${C.border}`, borderRadius: 999, padding: "5px 10px", textAlign: "center" }}>
          Local only
        </span>
      )}
      {syncOn ? (
        <button className="btn icon" onClick={() => { onSignOut(); closeMenu(); }}>Sign out</button>
      ) : cloudEnabled && onGoOnline ? (
        <button className="btn icon" onClick={() => { onGoOnline(); closeMenu(); }}>Sign in to sync</button>
      ) : null}
    </>
  );

  return (
    <div className="app" style={{ ...themeVars(C), minHeight: "100vh", background: C.bg, color: C.ink, fontFamily: font }}>

      {/* ===== header ===== */}
      <header style={{
        display: "flex", alignItems: "center", gap: 12, padding: "14px 20px",
        borderBottom: `1px solid ${C.border}`, background: C.surface, position: "sticky", top: 0, zIndex: 30,
        flexWrap: "wrap",
      }}>
        <div style={{ fontFamily: display, fontWeight: 800, fontSize: 18, letterSpacing: "-0.02em" }}>ALTITUDE</div>
        <div style={{ flex: 1 }} />
        <div title="Consecutive days with at least one completed pomodoro or task"
          style={{ fontSize: 13, fontWeight: 600, color: streak.current > 0 ? C.amber : C.muted }}>
          ⚑ {streak.current}d<span style={{ color: C.muted, fontWeight: 400 }}>{isPhone ? "" : ` streak · best ${streak.best}`}</span>
        </div>

        {isPhone ? (
          <>
            <button aria-label="Menu" aria-expanded={headerMenuOpen}
              className="btn icon" style={{ fontSize: 18, lineHeight: 1, padding: "4px 10px" }}
              onClick={(e) => { e.stopPropagation(); setHeaderMenuOpen((o) => !o); }}>☰</button>
            {headerMenuOpen && (
              <div onClick={(e) => e.stopPropagation()}
                style={{ position: "absolute", top: "100%", right: 12, marginTop: 8, zIndex: 40,
                  background: C.surface, border: `1px solid ${C.border}`, borderRadius: 12,
                  boxShadow: "0 10px 30px rgba(0,0,0,.22)", padding: 8, minWidth: 210,
                  display: "flex", flexDirection: "column", gap: 6 }}>
                {headerActions}
              </div>
            )}
          </>
        ) : headerActions}
      </header>

      {/* ===== mobile tab bar ===== */}
      {isPhone && (
        <div style={{ display: "flex", gap: 6, padding: "10px 16px", background: C.surface,
          borderBottom: `1px solid ${C.border}`, position: "sticky", top: 57, zIndex: 25 }}>
          {[["focus", "Focus"], ["track", "Track"], ["activity", "Activity"], ["goals", "Goals"],
            ["budget", "Budget"]].map(([k, label]) => (
            <button key={k} onClick={() => setMobileTab(k)}
              style={{ flex: 1, padding: "9px 2px", borderRadius: 9, fontFamily: font, fontWeight: 700,
                fontSize: 11, cursor: "pointer",
                border: `1px solid ${mobileTab === k ? C.accent : C.border}`,
                background: mobileTab === k ? C.accent : "transparent",
                color: mobileTab === k ? C.accentInk : C.muted }}>
              {label}
            </button>
          ))}
        </div>
      )}

      <main style={{
        display: isPhone && mobileTab !== "focus" && mobileTab !== "goals" ? "none" : "grid",
        gap: 20, padding: 20, maxWidth: 1200, margin: "0 auto",
        gridTemplateColumns: "minmax(300px, 380px) 1fr",
      }}>

        {/* ===== left: timer ===== */}
        <section className="timerPanel card" style={{
          padding: 22, alignSelf: "start", position: "sticky", top: 78,
          ...(isPhone ? { display: mobileTab === "focus" ? "block" : "none" } : {}),
        }}>
          <div style={{ display: "flex", gap: 6, marginBottom: 18 }}>
            {[["work", "Focus"], ["short", "Short break"], ["long", "Long break"]].map(([p, label]) => (
              <button key={p} onClick={() => timer.switchPhase(p)}
                className="btn" style={{ flex: 1, padding: "7px 4px", fontSize: 12,
                  background: timer.phase === p ? C.accent : "transparent",
                  color: timer.phase === p ? C.accentInk : C.muted,
                  border: timer.phase === p ? `1px solid ${C.accent}` : `1px solid transparent`,
                }}>{label}</button>
            ))}
          </div>

          <div style={{ display: "flex", justifyContent: "center", marginBottom: 8 }}>
            <svg width="220" height="220" viewBox="0 0 220 220" role="img" aria-label={`${timer.clock} remaining`}>
              <circle cx="110" cy="110" r="96" fill="none" stroke={C.ringTrack} strokeWidth="10" />
              <circle cx="110" cy="110" r="96" fill="none"
                stroke={timer.phase === "work" ? C.accent : C.amber} strokeWidth="10" strokeLinecap="round"
                strokeDasharray={2 * Math.PI * 96} strokeDashoffset={2 * Math.PI * 96 * (1 - timer.pct)}
                transform="rotate(-90 110 110)" style={{ transition: "stroke-dashoffset .3s linear" }} />
              <text x="110" y="104" textAnchor="middle"
                style={{ fontFamily: display, fontWeight: 700, fontSize: 44, fill: C.ink }}>{timer.clock}</text>
              <text x="110" y="132" textAnchor="middle" style={{ fontSize: 12, fill: C.muted }}>
                {timer.phase === "work" ? "focus session" : timer.phase === "short" ? "short break" : "long break"}
              </text>
            </svg>
          </div>

          <div style={{ display: "flex", gap: 8, justifyContent: "center", marginBottom: 14 }}>
            <button className="btn primary" style={{ minWidth: 96 }} onClick={timer.toggle}>
              {timer.running ? "Pause" : "Start"}
            </button>
            <button className="btn" onClick={() => timer.reset()}>Reset</button>
            <button className="btn" onClick={timer.skip}>Skip</button>
          </div>
          <div style={{ fontSize: 11, color: C.muted, textAlign: "center", marginBottom: 14 }}>
            Space start/pause · N new item · D log a distraction
          </div>

          {timer.banner && (
            <div style={{ background: C.surface2, border: `1px solid ${C.border}`, borderRadius: 10,
              padding: "10px 12px", fontSize: 13, marginBottom: 14, lineHeight: 1.5 }}>
              {timer.banner.text}
              <button onClick={timer.dismissBanner} className="btn icon" style={{ marginLeft: 8, padding: "2px 8px", fontSize: 11 }}>ok</button>
            </div>
          )}

          <div style={{ borderTop: `1px solid ${C.border}`, paddingTop: 14, marginBottom: 14 }}>
            <div className="eyebrow">ACTIVE TASK</div>
            {activeTask ? (
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <span style={{ fontSize: 14, fontWeight: 600, flex: 1 }}>{activeTask.title}</span>
                <button className="btn icon" onClick={() => setActiveTaskId(null)}>unlink</button>
              </div>
            ) : (
              <div style={{ fontSize: 13, color: C.muted }}>
                No task linked — sessions will still be logged. Pick a task from the tracker →
              </div>
            )}
            <div style={{ fontSize: 12, color: C.muted, marginTop: 8 }}>
              Today: <b style={{ color: C.ink }}>{pomToday}</b> pomodoro{pomToday !== 1 ? "s" : ""} ·
              This week: <b style={{ color: C.ink }}> {pomWeek}</b>
            </div>
          </div>

          <div style={{ borderTop: `1px solid ${C.border}`, paddingTop: 14, marginBottom: 14 }}>
            <div className="eyebrow">PARK A DISTRACTION</div>
            <div style={{ display: "flex", gap: 6 }}>
              <input ref={distractRef} value={distractText}
                onChange={(e) => setDistractText(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && logDistraction()}
                placeholder="Type it, drop it, back to work"
                className="field" style={{ flex: 1 }} />
              <button className="btn" onClick={logDistraction}>Park</button>
            </div>
          </div>

          <div style={{ borderTop: `1px solid ${C.border}`, paddingTop: 14, fontSize: 13, color: C.muted,
            fontStyle: "italic", display: "flex", gap: 8, alignItems: "center" }}>
            <span style={{ flex: 1 }}>“{QUOTES[quoteIdx]}”</span>
            <button className="btn icon" style={{ fontStyle: "normal" }} onClick={() => setQuoteIdx((i) => (i + 1) % QUOTES.length)}>↻</button>
          </div>
        </section>

        <PlanPanel C={C} font={font} ws={ws} plan={plan} addRef={addRef}
          isPhone={isPhone} isNarrow={isNarrow} phoneVisible={mobileTab === "goals"}
          notifState={notifState} onEnableReminders={enableReminders} />
      </main>

      {/* ===== track band (also the Track tab on phone) ===== */}
      <div style={{ maxWidth: 1200, margin: "0 auto", padding: "0 20px 20px",
        ...(isPhone ? { display: mobileTab === "track" ? "block" : "none", paddingTop: 20 } : {}) }}>
        {trackView === "habits" ? (
          <HabitsToday C={C} font={font} display={display} habits={habits} log={habitLog}
            dateKey={habitDate} onShift={shiftHabitDate} onToggle={toggleHabit}
            onManage={() => setShowHabitManager(true)} compact={isNarrow}
            viewSwitch={trackSwitch} loc={habitLoc} now={now} />
        ) : (
          <section className="card" style={{ padding: isNarrow ? 16 : 22 }}>
            <div style={{ display: "flex", alignItems: "center", gap: 10, marginBottom: 12, flexWrap: "wrap" }}>
              <div style={{ fontFamily: display, fontWeight: 700, fontSize: 15 }}>Track</div>
              {trackSwitch}
              <div style={{ flex: 1 }} />
              <button style={{ fontFamily: font, fontSize: 12, fontWeight: 600, cursor: "pointer",
                padding: "4px 10px", borderRadius: 8, border: `1px solid ${C.border}`,
                background: C.surface, color: C.muted }}
                onClick={() => setShowSinceManager(true)}>Edit trackers</button>
            </div>
            <SinceTracker C={C} font={font} display={display} items={sinceItems} log={sinceLog}
              onReset={resetSince} onManage={() => setShowSinceManager(true)} compact={isNarrow}
              armedId={armedReset} onArm={setArmedReset} onCancelArm={() => setArmedReset(null)} />
          </section>
        )}
      </div>

      {/* ===== activity band (also the Activity tab on phone) ===== */}
      <div style={{ maxWidth: 1200, margin: "0 auto", padding: "0 20px 28px",
        ...(isPhone ? { display: mobileTab === "activity" ? "block" : "none", paddingTop: 20 } : {}) }}>
        <section className="card" style={{ padding: 22 }}>
          <div style={{ display: "flex", alignItems: "center", gap: 10, marginBottom: 14, flexWrap: "wrap" }}>
            <div style={{ fontFamily: display, fontWeight: 700, fontSize: 15 }}>Activity</div>
            <div style={{ display: "flex", gap: 4 }}>
              {[["focus", "Focus"], ["habits", "Habits"]].map(([k, label]) => (
                <button key={k} onClick={() => setActivityView(k)}
                  className="btn icon" style={{ fontWeight: 600,
                    border: `1px solid ${activityView === k ? C.accent : C.border}`,
                    background: activityView === k ? C.accent : "transparent",
                    color: activityView === k ? C.accentInk : C.muted }}>{label}</button>
              ))}
            </div>
            <div style={{ flex: 1 }} />
            <div style={{ fontSize: 12, color: C.muted }}>
              {activityView === "focus"
                ? "a square per day — darker green = more pomodoros and tasks finished"
                : `⚑ ${habitStreak.current}d habit streak · best ${habitStreak.best}`}
            </div>
          </div>

          {activityView === "focus" ? (
            <>
              <Heatmap C={C} completions={completions} />
              {isPhone && (
                <div style={{ borderTop: `1px solid ${C.border}`, marginTop: 20, paddingTop: 18 }}>
                  <StatsView C={C} sessions={sessions} nodeById={nodeById} streak={streak} />
                </div>
              )}
            </>
          ) : (
            <HabitAnalytics C={C} font={font} display={display} habits={habits} log={habitLog} isPhone={isPhone} />
          )}
        </section>
      </div>

      {/* ===== budget band (local-only when signed out) ===== */}
      <div style={{ maxWidth: 1200, margin: "0 auto",
        paddingLeft: 20, paddingRight: 20, paddingBottom: 28, paddingTop: isPhone ? 20 : 0,
        ...(isPhone ? { display: mobileTab === "budget" ? "block" : "none" } : {}) }}>
        <BudgetView C={C} font={font} display={display} userId={userId}
          isPhone={isPhone} isNarrow={isNarrow}
          onToast={(msg, kind = "danger") => pushToast({ kind, title: msg })} />
      </div>

      {/* ===== modals ===== */}
      {showLog && (
        <Modal C={C} title="Distraction log" onClose={() => setShowLog(false)}>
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
                    <span style={{ fontSize: 11, color: C.muted, whiteSpace: "nowrap" }}>
                      {new Date(d.ts).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" })}
                    </span>
                    <span style={{ flex: 1 }}>{d.text}</span>
                    <button className="btn icon" onClick={() => setDistractions((x) => x.filter((y) => y.id !== d.id))}>done</button>
                  </div>
                ))}
              </div>
              <button className="btn" style={{ marginTop: 12 }} onClick={() => setDistractions([])}>Clear all</button>
            </>
          )}
        </Modal>
      )}

      {showDeadlines && (
        <Modal C={C} title="Deadlines" onClose={() => setShowDeadlines(false)}>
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
                    <button className="btn icon" onClick={() => { setFocusId(n.parentId); setShowDeadlines(false); }}>go</button>
                    <button className="btn icon" onClick={() => toggleDone(n.id)}>done</button>
                  </div>
                );
              })}
            </div>
          )}
        </Modal>
      )}

      {showSettings && (
        <Modal C={C} title="Timer settings" onClose={() => setShowSettings(false)}>
          {[["work", "Focus length (min)"], ["short", "Short break (min)"], ["long", "Long break (min)"], ["cyclesToLong", "Focus sessions before long break"]].map(
            ([k, label]) => (
              <label key={k} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: 14, marginBottom: 12 }}>
                {label}
                <input type="number" min="1" max="180" value={settings[k]}
                  onChange={(e) => {
                    const v = Math.max(1, parseInt(e.target.value) || 1);
                    setSettings((s) => ({ ...s, [k]: v }));
                    timer.lengthChanged(k, v);
                  }}
                  style={{ width: 80, padding: "6px 8px", borderRadius: 8, border: `1px solid ${C.border}`, background: C.bg, color: C.ink, fontFamily: font }} />
              </label>
            )
          )}
        </Modal>
      )}

      {showStats && (
        <Modal C={C} title="Focus stats" onClose={() => setShowStats(false)}>
          <StatsView C={C} sessions={sessions} nodeById={nodeById} streak={streak} />
        </Modal>
      )}

      {showHabitManager && (
        <Modal C={C} title="Edit habits" onClose={() => setShowHabitManager(false)}>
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
              onClick={() => { setShowHabitManager(false); setShowPrayerSettings(true); }}>
              🕌 Prayer times{prayer.label ? ` · ${prayer.label}` : " · set location"}
            </button>
          </div>
          <HabitManager C={C} font={font} habits={habits}
            onChange={(next) => { snapshot("habits"); setHabits(next); }}
            onLoadDemo={loadDemoHabits} onClearHistory={clearHabitHistory}
            hasHistory={Object.keys(habitLog).length > 0}
            allowDemo={!userId} isDemo={demoHabits} loc={habitLoc}
            onNeedLocation={() => { setShowHabitManager(false); setShowPrayerSettings(true); }} />
        </Modal>
      )}

      {showPrayerSettings && (
        <Modal C={C} title="Prayer times" onClose={() => setShowPrayerSettings(false)}>
          <PrayerSettings C={C} font={font} prayer={prayer}
            onChange={(next) => { snapshot("prayer settings"); setPrayer(next); }}
            hasPrayerHabits={hasPrayerHabit(habits)}
            onAddPrayerHabits={() => { addPrayerHabits(); setShowPrayerSettings(false); setShowHabitManager(true); }} />
        </Modal>
      )}

      {showSinceManager && (
        <Modal C={C} title="Edit trackers" onClose={() => setShowSinceManager(false)}>
          <SinceManager C={C} font={font} items={sinceItems} log={sinceLog}
            onChange={(next) => { snapshot("trackers"); setSinceItems(next); }}
            onAddReset={resetSince} onRemoveReset={removeSinceReset} />
        </Modal>
      )}

      {/* ===== toasts ===== */}
      <div style={{ position: "fixed", right: 16, bottom: 16, zIndex: 60, display: "flex", flexDirection: "column", gap: 8, maxWidth: 340 }}>
        {toasts.map((t) => {
          const col = t.kind === "danger" ? C.danger : t.kind === "amber" ? C.amber : C.accent;
          return (
            <div key={t.id} style={{ background: C.surface, color: C.ink, border: `1px solid ${C.border}`,
              borderLeft: `4px solid ${col}`, borderRadius: 10, padding: "12px 14px", boxShadow: "0 8px 24px rgba(0,0,0,.18)",
              animation: "toastIn .2s ease" }}>
              <div style={{ display: "flex", gap: 8, alignItems: "flex-start" }}>
                <div style={{ flex: 1 }}>
                  <div style={{ fontWeight: 700, fontSize: 14 }}>{t.title}</div>
                  {t.body && <div style={{ fontSize: 12, color: C.muted, marginTop: 2 }}>{t.body}</div>}
                </div>
                <button onClick={() => dismissToast(t.id)}
                  style={{ border: "none", background: "none", color: C.muted, cursor: "pointer", fontSize: 16, lineHeight: 1 }}>✕</button>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
