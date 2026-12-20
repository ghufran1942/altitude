import React, { useState } from "react";
import { Heatmap } from "../Heatmap.jsx";
import { StatsView } from "../StatsView.jsx";
import { HabitAnalytics } from "../habits/HabitAnalytics.jsx";

/* The focus heatmap (and, on a phone, the focus stats), or habit analytics. */
export function ActivityPanel({ C, font, display, isPhone, phoneVisible, completions, sessions, nodeById,
  streak, habitStreak, habits, habitLog }) {
  const [activityView, setActivityView] = useState("focus"); // focus | habits
  return (
    <div role="region" aria-label="Activity" style={{ maxWidth: 1200, margin: "0 auto", padding: "0 20px 28px",
      ...(isPhone ? { display: phoneVisible ? "block" : "none", paddingTop: 20 } : {}) }}>
      <section className="card" style={{ padding: 22 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 10, marginBottom: 14, flexWrap: "wrap" }}>
          <div style={{ fontFamily: display, fontWeight: 700, fontSize: 15 }}>Activity</div>
          <div role="group" aria-label="Activity view" style={{ display: "flex", gap: 4 }}>
            {[["focus", "Focus"], ["habits", "Habits"]].map(([k, label]) => (
              <button key={k} onClick={() => setActivityView(k)} aria-pressed={activityView === k}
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
  );
}
