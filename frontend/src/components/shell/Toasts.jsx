import React from "react";

/* Messages in the lower right corner. */
export function Toasts({ C, toasts, onDismiss }) {
  return (
    <div role="status" aria-live="polite" style={{ position: "fixed", right: 16, bottom: 16, zIndex: 60, display: "flex", flexDirection: "column", gap: 8, maxWidth: 340 }}>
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
              <button onClick={() => onDismiss(t.id)} aria-label="Dismiss"
                style={{ border: "none", background: "none", color: C.muted, cursor: "pointer", fontSize: 16, lineHeight: 1 }}>✕</button>
            </div>
          </div>
        );
      })}
    </div>
  );
}
