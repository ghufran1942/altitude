import React, { useEffect, useMemo, useRef, useState } from "react";
import { Modal } from "./components/Modal.jsx";
import { StatsView } from "./components/StatsView.jsx";
import { BudgetView } from "./components/budget/BudgetView.jsx";
import { DeadlinesDialog, upcomingDeadlines } from "./components/dialogs/DeadlinesDialog.jsx";
import { DistractionLog } from "./components/dialogs/DistractionLog.jsx";
import { HabitManagerDialog, PrayerDialog, SinceManagerDialog } from "./components/dialogs/TrackingDialogs.jsx";
import { ActivityPanel } from "./components/panels/ActivityPanel.jsx";
import { TrackPanel } from "./components/panels/TrackPanel.jsx";
import { PlanPanel } from "./components/plan/PlanPanel.jsx";
import { Header } from "./components/shell/Header.jsx";
import { TabBar } from "./components/shell/TabBar.jsx";
import { Toasts } from "./components/shell/Toasts.jsx";
import { TimerPanel } from "./components/timer/TimerPanel.jsx";
import { TimerSettings } from "./components/timer/TimerSettings.jsx";
import { useKeyboardShortcuts } from "./hooks/useKeyboardShortcuts.js";
import { usePlan } from "./hooks/usePlan.js";
import { useDeadlineReminders, useHabitReminders, useMinuteClock, useNotifPermission } from "./hooks/useReminders.js";
import { useTimer } from "./hooks/useTimer.js";
import { useToasts } from "./hooks/useToasts.js";
import { useTracking } from "./hooks/useTracking.js";
import { useViewport } from "./hooks/useViewport.js";
import { useWorkspace } from "./hooks/useWorkspace.js";
import { DEFAULT_SETTINGS, QUOTES } from "./lib/constants.js";
import { todayKey } from "./lib/dates.js";
import { streakFrom } from "./lib/habits.js";
import { prayerLoc } from "./lib/prayer/prayerTimes.js";
import { uid } from "./lib/util.js";
import { fonts, palettes, themeFor, themeVars } from "./theme/tokens.js";

/* ============================================================
   AltitudeApp — the signed-in or local-only app. The hooks hold the state
   and logic; this function connects them to the panels and dialogs.
   ============================================================ */
export function AltitudeApp({ userId = null, syncOn = false, accountEmail, onSignOut, onGoOnline }) {
  const ws = useWorkspace(userId, {
    // Both run after a render, so `timer` and `plan` below are set by then.
    onHydrate: (s) => timer.setRemaining((s?.settings?.work || DEFAULT_SETTINGS.work) * 60),
    onHistoryJump: () => plan.setEditingId(null),
  });
  const plan = usePlan(ws);
  const tracking = useTracking(ws);
  const { isPhone, isNarrow } = useViewport();
  const { toasts, pushToast, dismissToast } = useToasts();
  const { notifState, enableReminders } = useNotifPermission();
  const now = useMinuteClock();
  const habitLoc = useMemo(() => prayerLoc(ws.prayer), [ws.prayer]);
  useDeadlineReminders(ws, pushToast);
  useHabitReminders(ws, habitLoc, pushToast);

  const [quoteIdx, setQuoteIdx] = useState(() => Math.floor(Math.random() * QUOTES.length));
  const nextQuote = () => setQuoteIdx((i) => (i + 1) % QUOTES.length);
  const timer = useTimer(ws.settings, {
    onFocusDone: () => {
      ws.setSessions((s) => [...s, { ts: Date.now(), dateKey: todayKey(), taskId: ws.activeTaskId, minutes: ws.settings.work }]);
      ws.setCompletions((c) => [...c, todayKey()]);
    },
    onBreakDone: nextQuote,
  });

  const [mobileTab, setMobileTab] = useState("focus"); // focus | track | activity | goals | budget
  const [dialog, setDialog] = useState(null); // log | deadlines | settings | stats | habits | prayer | since
  const [armedReset, setArmedReset] = useState(null); // a Since reset waiting for confirmation
  const distractRef = useRef(null);
  const addRef = useRef(null);

  useKeyboardShortcuts({
    toggleTimer: timer.toggle, zoomOut: plan.zoomOut, undo: ws.undo, redo: ws.redo,
    focusDistraction: () => distractRef.current?.focus(),
    focusNewItem: () => addRef.current?.focus(),
  });
  useEffect(() => { document.body.style.background = themeFor(ws.dark).bg; }, [ws.dark]);

  const streak = useMemo(() => streakFrom(new Set(ws.completions)), [ws.completions]);

  if (!ws.loaded)
    return (
      <div style={{ fontFamily: fonts.body, padding: 40, color: palettes.light.muted }}>
        Loading your workspace…
      </div>
    );

  const C = themeFor(ws.dark);
  const font = fonts.body;
  const display = fonts.display;
  const deadlines = upcomingDeadlines(ws.nodes);
  const close = () => setDialog(null);
  const theme = { C, font, display };

  return (
    <div className="app" style={{ ...themeVars(C), minHeight: "100vh", background: C.bg, color: C.ink, fontFamily: font }}>
      <Header C={C} display={display} isPhone={isPhone} streak={streak}
        overdueCount={deadlines.overdue} soonCount={deadlines.soon} prayer={ws.prayer}
        distractionCount={ws.distractions.length} dark={ws.dark} onToggleDark={() => ws.setDark((d) => !d)}
        syncOn={syncOn} accountEmail={accountEmail} onSignOut={onSignOut} onGoOnline={onGoOnline}
        onOpen={setDialog} />
      {isPhone && <TabBar C={C} font={font} tab={mobileTab} onTab={setMobileTab} />}

      <main style={{
        display: isPhone && mobileTab !== "focus" && mobileTab !== "goals" ? "none" : "grid",
        gap: 20, padding: 20, maxWidth: 1200, margin: "0 auto",
        gridTemplateColumns: "minmax(300px, 380px) 1fr",
      }}>
        <TimerPanel {...theme} timer={timer} isPhone={isPhone} phoneVisible={mobileTab === "focus"}
          activeTask={ws.activeTaskId ? plan.nodeById.get(ws.activeTaskId) : null}
          onUnlink={() => ws.setActiveTaskId(null)} sessions={ws.sessions} distractRef={distractRef}
          onPark={(text) => ws.setDistractions((d) => [{ id: uid(), ts: Date.now(), text }, ...d])}
          quote={QUOTES[quoteIdx]} onNextQuote={nextQuote} />
        <PlanPanel C={C} font={font} display={display} ws={ws} plan={plan} addRef={addRef}
          isPhone={isPhone} isNarrow={isNarrow} phoneVisible={mobileTab === "goals"}
          notifState={notifState} onEnableReminders={enableReminders} />
      </main>

      <TrackPanel {...theme} isPhone={isPhone} isNarrow={isNarrow} phoneVisible={mobileTab === "track"}
        habits={ws.habits} habitLog={ws.habitLog} sinceItems={ws.sinceItems} sinceLog={ws.sinceLog}
        tracking={tracking} loc={habitLoc} now={now} armedReset={armedReset} onArm={setArmedReset}
        onOpen={setDialog} />
      <ActivityPanel {...theme} isPhone={isPhone} phoneVisible={mobileTab === "activity"}
        completions={ws.completions} sessions={ws.sessions} nodeById={plan.nodeById} streak={streak}
        habitStreak={tracking.habitStreak} habits={ws.habits} habitLog={ws.habitLog} />

      {/* budget (local-only when signed out) */}
      <div role="region" aria-label="Budget" style={{ maxWidth: 1200, margin: "0 auto",
        paddingLeft: 20, paddingRight: 20, paddingBottom: 28, paddingTop: isPhone ? 20 : 0,
        ...(isPhone ? { display: mobileTab === "budget" ? "block" : "none" } : {}) }}>
        <BudgetView {...theme} userId={userId} isPhone={isPhone} isNarrow={isNarrow}
          onToast={(msg, kind = "danger") => pushToast({ kind, title: msg })} />
      </div>

      {dialog === "log" && (
        <DistractionLog C={C} distractions={ws.distractions} onChange={ws.setDistractions} onClose={close} />
      )}
      {dialog === "deadlines" && (
        <DeadlinesDialog C={C} deadlineItems={deadlines.items} notifState={notifState}
          enableReminders={enableReminders} onGo={(n) => plan.setFocusId(n.parentId)}
          onDone={(n) => plan.toggleDone(n.id)} onClose={close} />
      )}
      {dialog === "settings" && (
        <TimerSettings C={C} font={font} settings={ws.settings} onClose={close}
          onChange={(k, v) => { ws.setSettings((s) => ({ ...s, [k]: v })); timer.lengthChanged(k, v); }} />
      )}
      {dialog === "stats" && (
        <Modal C={C} title="Focus stats" onClose={close}>
          <StatsView C={C} sessions={ws.sessions} nodeById={plan.nodeById} streak={streak} />
        </Modal>
      )}
      {dialog === "habits" && (
        <HabitManagerDialog C={C} font={font} habits={ws.habits} habitLog={ws.habitLog}
          demoHabits={ws.demoHabits} prayer={ws.prayer} notifState={notifState}
          enableReminders={enableReminders} allowDemo={!userId} loc={habitLoc} tracking={tracking}
          onOpen={setDialog} onClose={close} />
      )}
      {dialog === "prayer" && (
        <PrayerDialog C={C} font={font} prayer={ws.prayer} habits={ws.habits} tracking={tracking}
          onChange={(next) => { ws.snapshot("prayer settings"); ws.setPrayer(next); }}
          onOpen={setDialog} onClose={close} />
      )}
      {dialog === "since" && (
        <SinceManagerDialog C={C} font={font} sinceItems={ws.sinceItems} sinceLog={ws.sinceLog}
          tracking={tracking} onArm={setArmedReset} onClose={close}
          onChange={(next) => { ws.snapshot("trackers"); ws.setSinceItems(next); }} />
      )}

      <Toasts C={C} toasts={toasts} onDismiss={dismissToast} />
    </div>
  );
}
