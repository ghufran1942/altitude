import { useCallback, useEffect, useState } from "react";
import { DEFAULT_SETTINGS } from "../lib/constants.js";
import { chime } from "../lib/util.js";

const BREAK_TEXT = {
  long: "Long break earned. Genuinely step away — stretch, water, window. The work will be here.",
  short: "Break earned, no strings attached. Stand up, look far away, breathe. You did the thing.",
};
const WORK_TEXT = "Fresh session ready when you are. Smallest next action first.";

/* The Pomodoro timer: focus, short break, long break.

   The end time is stored, not a countdown, so a tab that sleeps still ends
   on time. When a phase ends:
   - focus that ran to the end calls onFocusDone() (the caller logs it);
   - a break that ends or is skipped calls onBreakDone().
   Both callbacks are the ones from the render where the timer started. */
export function useTimer(settings, { onFocusDone, onBreakDone }) {
  const [phase, setPhase] = useState("work");
  const [running, setRunning] = useState(false);
  const [endsAt, setEndsAt] = useState(null);
  const [remaining, setRemaining] = useState(DEFAULT_SETTINGS.work * 60);
  const [cycleCount, setCycleCount] = useState(0);
  const [banner, setBanner] = useState(null);

  const phaseDuration = useCallback(
    (p) => (p === "work" ? settings.work : p === "short" ? settings.short : settings.long) * 60,
    [settings]
  );

  function onPhaseEnd(skipped = false) {
    setRunning(false);
    setEndsAt(null);
    if (!skipped) chime();
    if (phase === "work") {
      if (!skipped) onFocusDone();
      const nextCycles = cycleCount + 1;
      setCycleCount(nextCycles);
      const nextPhase = nextCycles % settings.cyclesToLong === 0 ? "long" : "short";
      setPhase(nextPhase);
      setRemaining(phaseDuration(nextPhase));
      setBanner({ kind: "break", text: BREAK_TEXT[nextPhase] });
    } else {
      setPhase("work");
      setRemaining(phaseDuration("work"));
      setBanner({ kind: "work", text: WORK_TEXT });
      onBreakDone();
    }
  }

  useEffect(() => {
    if (!running || !endsAt) return;
    const iv = setInterval(() => {
      const left = Math.max(0, Math.round((endsAt - Date.now()) / 1000));
      setRemaining(left);
      if (left <= 0) {
        clearInterval(iv);
        onPhaseEnd();
      }
    }, 250);
    return () => clearInterval(iv);
  }, [running, endsAt]); // eslint-disable-line

  function start() {
    setBanner(null);
    setEndsAt(Date.now() + remaining * 1000);
    setRunning(true);
  }
  function pause() { setRunning(false); setEndsAt(null); }
  function reset(p = phase) { setRunning(false); setEndsAt(null); setRemaining(phaseDuration(p)); }

  const total = phaseDuration(phase);
  return {
    phase, running, remaining, banner,
    pct: total > 0 ? 1 - remaining / total : 0,
    clock: `${String(Math.floor(remaining / 60)).padStart(2, "0")}:${String(remaining % 60).padStart(2, "0")}`,
    start, pause, reset,
    toggle: () => (running ? pause() : start()),
    switchPhase: (p) => { setPhase(p); reset(p); },
    skip: () => onPhaseEnd(true),
    dismissBanner: () => setBanner(null),
    /* A new length applies at once to the phase it belongs to, if stopped. */
    lengthChanged: (p, minutes) => { if (!running && p === phase) setRemaining(minutes * 60); },
    /* After a workspace load: a fresh focus length. */
    setRemaining,
  };
}
