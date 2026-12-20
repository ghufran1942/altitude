import React, { useMemo, useState } from "react";
import { daysAgoKey, todayKey } from "../../lib/dates.js";

/* The left panel: the timer ring and controls, the active task with
   today's and this week's sessions, the distraction field and a quote.
   timer is the object from useTimer. */
export function TimerPanel({ C, display, timer, isPhone, phoneVisible, activeTask, onUnlink, sessions,
  distractRef, onPark, quote, onNextQuote }) {
  const [distractText, setDistractText] = useState("");
  function logDistraction() {
    const t = distractText.trim();
    if (!t) return;
    onPark(t);
    setDistractText("");
  }

  const pomToday = sessions.filter((s) => s.dateKey === todayKey()).length;
  const pomWeek = useMemo(() => {
    const keys = new Set(Array.from({ length: 7 }, (_, i) => daysAgoKey(i)));
    return sessions.filter((s) => keys.has(s.dateKey)).length;
  }, [sessions]);

  return (
    <section className="timerPanel card" aria-label="Timer" style={{
      padding: 22, alignSelf: "start", position: "sticky", top: 78,
      ...(isPhone ? { display: phoneVisible ? "block" : "none" } : {}),
    }}>
      <div role="group" aria-label="Timer phase" style={{ display: "flex", gap: 6, marginBottom: 18 }}>
        {[["work", "Focus"], ["short", "Short break"], ["long", "Long break"]].map(([p, label]) => (
          <button key={p} onClick={() => timer.switchPhase(p)} aria-pressed={timer.phase === p}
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
          <button onClick={timer.dismissBanner} aria-label="Dismiss message" className="btn icon" style={{ marginLeft: 8, padding: "2px 8px", fontSize: 11 }}>ok</button>
        </div>
      )}

      <div style={{ borderTop: `1px solid ${C.border}`, paddingTop: 14, marginBottom: 14 }}>
        <div className="eyebrow">ACTIVE TASK</div>
        {activeTask ? (
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <span style={{ fontSize: 14, fontWeight: 600, flex: 1 }}>{activeTask.title}</span>
            <button className="btn icon" onClick={onUnlink}>unlink</button>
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
        <span style={{ flex: 1 }}>“{quote}”</span>
        <button className="btn icon" style={{ fontStyle: "normal" }} onClick={onNextQuote} aria-label="Next quote">↻</button>
      </div>
    </section>
  );
}
