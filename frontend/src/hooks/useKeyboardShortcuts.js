import { useEffect, useRef } from "react";

const typing = () => ["INPUT", "TEXTAREA"].includes(document.activeElement?.tagName);

/* App-wide keys, ignored while the user types in a field:
   ⌘Z / ⇧⌘Z undo and redo, Space starts or pauses the timer, D and N focus
   the distraction and new-item fields, Escape zooms out one level.
   Handlers are read at key time, so they are never stale. */
export function useKeyboardShortcuts(handlers) {
  const ref = useRef(handlers);
  ref.current = handlers;
  useEffect(() => {
    function onKey(e) {
      const h = ref.current;
      const mod = e.metaKey || e.ctrlKey;
      if (mod && (e.key === "z" || e.key === "Z")) {
        // inside a text field the browser's own text undo is the right behaviour
        if (typing()) return;
        e.preventDefault();
        e.shiftKey ? h.redo() : h.undo();
        return;
      }
      if (typing() || mod) return;
      if (e.code === "Space") { e.preventDefault(); h.toggleTimer(); }
      else if (e.key === "d") { e.preventDefault(); h.focusDistraction(); }
      else if (e.key === "n") { e.preventDefault(); h.focusNewItem(); }
      else if (e.key === "Escape") { h.zoomOut(); }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}
