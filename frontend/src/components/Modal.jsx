import React, { useEffect, useId, useRef } from "react";

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/* A dialog over the page.
   - Screen readers hear its title and that the page behind is inactive.
   - Escape, the ✕ button or a click outside closes it.
   - Focus moves into the dialog, Tab stays inside it, and focus goes back
     to the control that opened it when it closes. */
export function Modal({ C, title, onClose, children }) {
  const titleId = useId();
  const panel = useRef(null);

  useEffect(() => {
    const opener = document.activeElement;
    panel.current?.focus();
    return () => { if (opener && document.contains(opener)) opener.focus(); };
  }, []);

  function onKeyDown(e) {
    if (e.key === "Escape") {
      e.stopPropagation(); // Escape here closes the dialog, it does not zoom the plan out
      onClose();
      return;
    }
    if (e.key !== "Tab") return;
    const items = [...panel.current.querySelectorAll(FOCUSABLE)];
    if (!items.length) return;
    const first = items[0];
    const last = items[items.length - 1];
    if (e.shiftKey && (document.activeElement === first || document.activeElement === panel.current)) {
      e.preventDefault(); last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault(); first.focus();
    }
  }

  return (
    <div onClick={onClose} style={{ position: "fixed", inset: 0, background: "rgba(10,16,20,.45)", zIndex: 50,
      display: "flex", alignItems: "center", justifyContent: "center", padding: 16 }}>
      <div ref={panel} role="dialog" aria-modal="true" aria-labelledby={titleId} tabIndex={-1}
        onKeyDown={onKeyDown} onClick={(e) => e.stopPropagation()}
        style={{ background: C.surface, color: C.ink, borderRadius: 14, outline: "none",
          border: `1px solid ${C.border}`, padding: 22, width: "100%", maxWidth: 520, maxHeight: "85vh", overflowY: "auto" }}>
        <div style={{ display: "flex", alignItems: "center", marginBottom: 16 }}>
          <h2 id={titleId} style={{ fontWeight: 700, fontSize: 16, flex: 1, margin: 0 }}>{title}</h2>
          <button onClick={onClose} aria-label="Close" style={{ border: `1px solid ${C.border}`, background: C.surface, color: C.muted,
            borderRadius: 8, padding: "4px 10px", cursor: "pointer", fontSize: 13 }}>✕</button>
        </div>
        {children}
      </div>
    </div>
  );
}
