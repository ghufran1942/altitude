import React, { useState } from "react";
import { HabitsToday } from "../habits/HabitsToday.jsx";
import { SinceTracker } from "../since/SinceTracker.jsx";

/* Habits for one day, or the Since counters. A counter resets in two steps:
   armedReset is the one waiting for confirmation. tracking is the object
   from useTracking. */
export function TrackPanel({ C, font, display, isPhone, isNarrow, phoneVisible, habits, habitLog, sinceItems,
  sinceLog, tracking, loc, now, armedReset, onArm, onOpen }) {
  const [trackView, setTrackView] = useState("habits"); // habits | since
  // one control, rendered inside whichever panel is showing
  const trackSwitch = (
    <div role="group" aria-label="Track view" style={{ display: "flex", gap: 4 }}>
      {[["habits", "Habits"], ["since", "Since"]].map(([k, label]) => (
        <button key={k} onClick={() => { setTrackView(k); onArm(null); }} aria-pressed={trackView === k}
          className="btn icon" style={{ fontWeight: 600,
            border: `1px solid ${trackView === k ? C.accent : C.border}`,
            background: trackView === k ? C.accent : "transparent",
            color: trackView === k ? C.accentInk : C.muted }}>{label}</button>
      ))}
    </div>
  );

  return (
    <div role="region" aria-label="Track" style={{ maxWidth: 1200, margin: "0 auto", padding: "0 20px 20px",
      ...(isPhone ? { display: phoneVisible ? "block" : "none", paddingTop: 20 } : {}) }}>
      {trackView === "habits" ? (
        <HabitsToday C={C} font={font} display={display} habits={habits} log={habitLog}
          dateKey={tracking.habitDate} onShift={tracking.shiftHabitDate} onToggle={tracking.toggleHabit}
          onManage={() => onOpen("habits")} compact={isNarrow}
          viewSwitch={trackSwitch} loc={loc} now={now} />
      ) : (
        <section className="card" style={{ padding: isNarrow ? 16 : 22 }}>
          <div style={{ display: "flex", alignItems: "center", gap: 10, marginBottom: 12, flexWrap: "wrap" }}>
            <div style={{ fontFamily: display, fontWeight: 700, fontSize: 15 }}>Track</div>
            {trackSwitch}
            <div style={{ flex: 1 }} />
            <button style={{ fontFamily: font, fontSize: 12, fontWeight: 600, cursor: "pointer",
              padding: "4px 10px", borderRadius: 8, border: `1px solid ${C.border}`,
              background: C.surface, color: C.muted }}
              onClick={() => onOpen("since")}>Edit trackers</button>
          </div>
          <SinceTracker C={C} font={font} display={display} items={sinceItems} log={sinceLog}
            onReset={(id, k) => { tracking.resetSince(id, k); onArm(null); }} onManage={() => onOpen("since")} compact={isNarrow}
            armedId={armedReset} onArm={onArm} onCancelArm={() => onArm(null)} />
        </section>
      )}
    </div>
  );
}
