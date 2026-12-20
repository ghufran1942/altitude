import React, { useCallback, useState } from "react";
import { cloudEnabled } from "../../api.js";
import { useOutsideClick } from "../../hooks/useOutsideClick.js";

/* The top bar: name, streak, and the actions. On a phone the actions fold
   into a menu. onOpen(name) opens one of the app's dialogs. */
export function Header({ C, display, isPhone, streak, overdueCount, soonCount, prayer, distractionCount,
  dark, onToggleDark, syncOn, accountEmail, onSignOut, onGoOnline, onOpen }) {
  const [headerMenuOpen, setHeaderMenuOpen] = useState(false);
  const closeMenu = useCallback(() => setHeaderMenuOpen(false), []);
  useOutsideClick(headerMenuOpen, closeMenu);

  const headerActions = (
  <>
    <button className="btn icon" style={{ ...(overdueCount ? { borderColor: C.danger, color: C.danger } : soonCount ? { borderColor: C.amber, color: C.amber } : {}) }}
      onClick={() => { onOpen("deadlines"); closeMenu(); }}>
      Deadlines{overdueCount ? ` · ${overdueCount} overdue` : soonCount ? ` · ${soonCount} soon` : ""}
    </button>
    <button className="btn icon" onClick={() => { onOpen("prayer"); closeMenu(); }}>
      Prayer times{prayer.label ? ` · ${prayer.label}` : ""}
    </button>
    <button className="btn icon" onClick={() => { onOpen("stats"); closeMenu(); }}>Stats</button>
    <button className="btn icon" onClick={() => { onOpen("log"); closeMenu(); }}>
      Distraction log{distractionCount ? ` (${distractionCount})` : ""}
    </button>
    <button className="btn icon" onClick={() => { onOpen("settings"); closeMenu(); }}>Timer settings</button>
    <button className="btn icon" onClick={() => { onToggleDark(); closeMenu(); }}>{dark ? "Light" : "Dark"}</button>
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
  );
}
