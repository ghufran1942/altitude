import { useRef, useState } from "react";

/* Drag a row to reorder or re-nest it. pos is "before" | "after" (a sibling
   of the target) or "inside" (the target's last child). Hovering inside a
   closed row for 550 ms opens it. plan is the object from usePlan. */
export function useTreeDrag(plan, { snapshot, setNodes }) {
  const [dragId, setDragId] = useState(null);
  const [dropAt, setDropAt] = useState(null); // { id, pos }
  // the live drag is mirrored in a ref: pointerup must not read stale state
  const drag = useRef({ id: null, drop: null, spring: null, springId: null });
  const { moveNode } = plan;

  /* Pointer-based drag rather than HTML5 drag events, so the same code path
     works with a mouse and with touch in the Capacitor build. */
  function startDrag(id, e) {
    if (e.button != null && e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    drag.current.id = id;
    drag.current.drop = null;
    setDragId(id);

    const clearSpring = () => { clearTimeout(drag.current.spring); drag.current.springId = null; };

    const onMove = (ev) => {
      const el = document.elementFromPoint(ev.clientX, ev.clientY)?.closest?.("[data-node-id]");
      const overId = el?.getAttribute("data-node-id");
      if (!overId || overId === drag.current.id) { drag.current.drop = null; setDropAt(null); clearSpring(); return; }
      const r = el.getBoundingClientRect();
      const rel = (ev.clientY - r.top) / r.height;
      const pos = rel < 0.28 ? "before" : rel > 0.72 ? "after" : "inside";
      drag.current.drop = { id: overId, pos };
      setDropAt((d) => (d && d.id === overId && d.pos === pos ? d : { id: overId, pos }));
      // hovering "inside" a closed parent springs it open, so you can reach into it
      if (pos === "inside") {
        if (drag.current.springId !== overId) {
          clearSpring();
          drag.current.springId = overId;
          drag.current.spring = setTimeout(
            () => setNodes((ns) => ns.map((n) => (n.id === overId ? { ...n, expanded: true } : n))),
            550
          );
        }
      } else clearSpring();
    };

    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
      clearSpring();
      const d = drag.current.drop;
      if (d) { snapshot("move"); moveNode(drag.current.id, d.id, d.pos); }
      drag.current.id = null;
      drag.current.drop = null;
      setDragId(null);
      setDropAt(null);
    };

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
  }

  return { dragId, dropAt, startDrag };
}
