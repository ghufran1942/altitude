import React, { useCallback, useEffect, useRef, useState } from "react";
import { cloudEnabled } from "../../api.js";
import { useOutsideClick } from "../../hooks/useOutsideClick.js";

/* The top bar: name, streak, the two status buttons (deadlines, prayer
   times) and a menu for the rest. On a phone the status buttons go into the
   menu too. onOpen(name) opens one of the app's dialogs. */
export function Header({ C, display, isPhone, streak, overdueCount, soonCount, prayer, distractionCount,
  dark, onToggleDark, syncOn, accountEmail, onSignOut, onGoOnline, onOpen }) {
  const [headerMenuOpen, setHeaderMenuOpen] = useState(false);
  const closeMenu = useCallback(() => setHeaderMenuOpen(false), []);
  useOutsideClick(headerMenuOpen, closeMenu);
  const menuButton = useRef(null);
  useEffect(() => {
    if (!headerMenuOpen) return undefined;
    const onKey = (e) => { if (e.key === "Escape") { closeMenu(); menuButton.current?.focus(); } };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [headerMenuOpen, closeMenu]);
  // The menu item that opens a dialog disappears with the menu: give focus to
  // the menu button first, so the dialog gives it back there when it closes.
  const pick = (fn) => () => { if (headerMenuOpen) menuButton.current?.focus(); closeMenu(); fn(); };

  const deadlineColor = overdueCount ? C.danger : soonCount ? C.amber : null;
  // In the bar: bordered buttons. In the menu: a plain list (base.css .menuItem).
  const statusActions = (inMenu) => (
  <>
    <button className={inMenu ? "menuItem" : "btn icon"}
      style={deadlineColor ? { color: deadlineColor, ...(inMenu ? {} : { borderColor: deadlineColor }) } : undefined}
      onClick={pick(() => onOpen("deadlines"))}>
      Deadlines{overdueCount ? ` · ${overdueCount} overdue` : soonCount ? ` · ${soonCount} soon` : ""}
    </button>
    <button className={inMenu ? "menuItem" : "btn icon"} onClick={pick(() => onOpen("prayer"))}>
      Prayer times{prayer.label ? ` · ${prayer.label}` : ""}
    </button>
  </>
  );

  const menuActions = (
  <>
    <button className="menuItem" onClick={pick(() => onOpen("stats"))}>Stats</button>
    <button className="menuItem" onClick={pick(() => onOpen("log"))}>
      Distraction log{distractionCount ? ` (${distractionCount})` : ""}
    </button>
    <button className="menuItem" onClick={pick(() => onOpen("settings"))}>Timer settings</button>
    <button className="menuItem" onClick={pick(onToggleDark)}>{dark ? "Light" : "Dark"}</button>
    <div style={{ borderTop: `1px solid ${C.border}`, margin: "4px 0" }} />
    {syncOn ? (
      <div title={accountEmail ? `Synced · ${accountEmail}` : "Synced across your devices"}
        style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 12, fontWeight: 600, color: C.accent, padding: "6px 12px" }}>
        <span style={{ width: 7, height: 7, borderRadius: 999, background: C.accent }} /> Synced
      </div>
    ) : (
      <div title="Data is stored on this device only" style={{ fontSize: 12, color: C.muted, padding: "6px 12px" }}>
        Local only
      </div>
    )}
    {syncOn ? (
      <button className="menuItem" onClick={pick(onSignOut)}>Sign out</button>
    ) : cloudEnabled && onGoOnline ? (
      <button className="menuItem" onClick={pick(onGoOnline)}>Sign in to sync</button>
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

    {!isPhone && statusActions(false)}
    <button ref={menuButton} aria-label="Menu" aria-expanded={headerMenuOpen} aria-haspopup="true"
      className="btn icon" style={isPhone ? { fontSize: 18, lineHeight: 1, padding: "4px 10px" } : undefined}
      onClick={(e) => { e.stopPropagation(); setHeaderMenuOpen((o) => !o); }}>
      {isPhone ? "☰" : "Menu ▾"}
    </button>
    {headerMenuOpen && (
      <div onClick={(e) => e.stopPropagation()}
        style={{ position: "absolute", top: "100%", right: 12, marginTop: 8, zIndex: 40,
          background: C.surface, border: `1px solid ${C.border}`, borderRadius: 12,
          boxShadow: "0 10px 30px rgba(0,0,0,.22)", padding: 6, minWidth: 210,
          display: "flex", flexDirection: "column", gap: 2 }}>
        {isPhone && statusActions(true)}
        {menuActions}
      </div>
    )}
  </header>
  );
}
