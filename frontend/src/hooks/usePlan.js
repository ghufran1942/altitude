import { useCallback, useMemo, useState } from "react";
import { todayKey } from "../lib/dates.js";
import { counts, endOfSubtree, isHeading, rollUp } from "../lib/tree.js";
import { uid } from "../lib/util.js";

/* The plan tree: what is shown (zoom, expanded rows, the row being edited)
   and every change to it. Changes that the user can undo call
   ws.snapshot() first. ws is the object from useWorkspace. */
export function usePlan(ws) {
  const { nodes, setNodes, setCompletions, setReminded, activeTaskId, setActiveTaskId, snapshot } = ws;
  const [focusId, setFocusId] = useState(null); // the zoomed-in node, or null for the top
  const [editingId, setEditingId] = useState(null);
  const [editSeq, setEditSeq] = useState(0); // bumped to pull focus back after a structural edit

  /* ---------- hierarchy helpers ---------- */
  const byParent = useMemo(() => {
    const m = new Map();
    nodes.forEach((n) => {
      if (!m.has(n.parentId)) m.set(n.parentId, []);
      m.get(n.parentId).push(n);
    });
    return m;
  }, [nodes]);

  const nodeById = useMemo(() => {
    const m = new Map();
    nodes.forEach((n) => m.set(n.id, n));
    return m;
  }, [nodes]);

  /* Progress counts DIRECT children only — a half-finished subtree still reads
     as one unchecked child. Leaves get no bar at all. */
  const progressOf = useCallback(
    (id) => {
      const kids = (byParent.get(id) || []).filter((k) => counts(k, byParent));
      if (!kids.length) return null;
      return { done: kids.filter((k) => k.done).length, total: kids.length };
    },
    [byParent]
  );

  /* The tree, flattened to rows in display order. Depth is derived from the
     parent chain, so nesting has no ceiling. Collapsed nodes hide their subtree. */
  const visibleRows = useMemo(() => {
    const rows = [];
    (function walk(parentId, depth) {
      (byParent.get(parentId) || []).forEach((n) => {
        rows.push({ n, depth });
        if (n.expanded) walk(n.id, depth + 1); // condensed by default — open on demand
      });
    })(focusId, 0);
    return rows;
  }, [byParent, focusId]);

  const zoomOut = useCallback(
    () => setFocusId((f) => (f ? nodeById.get(f)?.parentId ?? null : null)),
    [nodeById]
  );

  const descendantsOf = useCallback((id) => {
    const set = new Set([id]);
    let grew = true;
    while (grew) {
      grew = false;
      nodes.forEach((n) => {
        if (n.parentId && set.has(n.parentId) && !set.has(n.id)) { set.add(n.id); grew = true; }
      });
    }
    return set;
  }, [nodes]);


  function addNodes(parentId, titles, type = "item") {
    const clean = titles.map((t) => t.trim()).filter(Boolean);
    if (!clean.length) return;
    snapshot(clean.length > 1 ? "add items" : "add");
    const made = clean.map((t) => ({ id: uid(), parentId, title: t, done: false, deadline: null,
      ...(type === "heading" ? { type: "heading" } : {}) }));
    // adding an open item under a finished parent re-opens the parent, via rollUp
    setNodes((ns) => rollUp([...ns.map((n) => (n.id === parentId ? { ...n, expanded: true } : n)), ...made]));
  }
  function addNode(parentId, title, type = "item") {
    addNodes(parentId, [title], type);
  }
  function toggleExpand(id, deep = false) {
    const next = !nodeById.get(id)?.expanded;
    const scope = deep ? descendantsOf(id) : new Set([id]);
    setNodes((ns) => ns.map((n) => (scope.has(n.id) ? { ...n, expanded: next } : n)));
  }
  function renameNode(id, title) {
    if (nodeById.get(id)?.title === title) return;
    snapshot("rename");
    setNodes((ns) => ns.map((n) => (n.id === id ? { ...n, title } : n)));
  }
  function deleteNode(id, quiet = false) {
    const toKill = descendantsOf(id);
    if (!quiet) snapshot(toKill.size > 1 ? "delete branch" : "delete");
    setNodes((ns) => rollUp(ns.filter((n) => !toKill.has(n.id))));
    if (toKill.has(activeTaskId)) setActiveTaskId(null);
    if (toKill.has(focusId)) setFocusId(nodeById.get(id)?.parentId ?? null);
    setReminded((r) => {
      const c = { ...r };
      toKill.forEach((k) => delete c[k]);
      return c;
    });
  }
  function toggleDone(id) {
    const n = nodeById.get(id);
    if (!n) return;
    const newDone = !n.done;
    const sub = descendantsOf(id); // includes id itself
    snapshot(newDone ? "check" : "uncheck");

    /* The heatmap should measure work, not clicks. Only leaf items that actually
       flip state count — parents are containers, and headings aren't work. Each
       one carries a doneAt so unchecking can retract the right day's entry. */
    const flipped = [...sub]
      .map((k) => nodeById.get(k))
      .filter((x) => x && !isHeading(x) && !(byParent.get(x.id) || []).length && !!x.done !== newDone);
    const flippedIds = new Set(flipped.map((x) => x.id));
    const stamp = new Date().toISOString();

    setNodes((ns) => rollUp(ns.map((x) => {
      if (!sub.has(x.id)) return x;
      if (!flippedIds.has(x.id)) return { ...x, done: newDone };
      return newDone ? { ...x, done: true, doneAt: stamp } : { ...x, done: false, doneAt: null };
    })));

    if (newDone) {
      const key = todayKey();
      setCompletions((c) => [...c, ...flipped.map(() => key)]);
    } else if (flipped.length) {
      // retract one entry per item, on the day it was actually completed
      const owed = {};
      flipped.forEach((x) => {
        if (!x.doneAt) return; // pre-doneAt data: nothing reliable to retract
        const k = todayKey(new Date(x.doneAt));
        owed[k] = (owed[k] || 0) + 1;
      });
      setCompletions((c) => c.filter((k) => (owed[k] ? (owed[k]--, false) : true)));
    }
    setReminded((r) => { const c = { ...r }; sub.forEach((k) => delete c[k]); return c; }); // allow re-remind if reopened
  }
  function setDeadline(id, iso) {
    snapshot("deadline");
    setNodes((ns) => ns.map((n) => (n.id === id ? { ...n, deadline: iso } : n)));
    setReminded((r) => { const c = { ...r }; delete c[id]; return c; });
  }
  function reparentNode(id, newParentId) {
    if (newParentId === id) return;
    const desc = descendantsOf(id);
    if (newParentId && desc.has(newParentId)) return; // can't move a node inside itself
    snapshot("move");
    // depth is derived, so the whole subtree just comes along — nothing to shift
    setNodes((ns) => rollUp(ns.map((n) => (n.id === id ? { ...n, parentId: newParentId } : n))));
  }

  /* Drag/drop move. pos is "before" | "after" (reorder as a sibling of target)
     or "inside" (become target's last child). The whole subtree travels along. */
  function moveNode(dragId, targetId, pos) {
    if (!dragId || !targetId || dragId === targetId) return;
    const sub = descendantsOf(dragId);
    if (sub.has(targetId)) return; // can't drop a node into its own subtree
    setNodes((ns) => {
      const moving = ns.filter((n) => sub.has(n.id)); // already in tree order
      const rest = ns.filter((n) => !sub.has(n.id));
      const ti = rest.findIndex((n) => n.id === targetId);
      if (ti < 0) return ns;
      const newParent = pos === "inside" ? targetId : rest[ti].parentId;
      let at = ti;
      if (pos !== "before") {
        // step past the target's own descendants so we land below them
        const own = new Set([targetId]);
        at = ti + 1;
        while (at < rest.length && own.has(rest[at].parentId)) { own.add(rest[at].id); at++; }
      }
      const moved = moving.map((n) => (n.id === dragId ? { ...n, parentId: newParent } : n));
      const merged = [...rest.slice(0, at), ...moved, ...rest.slice(at)];
      return rollUp(pos === "inside" ? merged.map((n) => (n.id === targetId ? { ...n, expanded: true } : n)) : merged);
    });
  }
  /* ---------- outliner editing ---------- */
  /* New sibling directly below `afterId`, below its subtree, opened for typing. */
  function addSiblingAfter(afterId) {
    const src = nodeById.get(afterId);
    if (!src) return;
    const node = { id: uid(), parentId: src.parentId, title: "", done: false, deadline: null };
    snapshot("add");
    setNodes((ns) => {
      const i = ns.findIndex((x) => x.id === afterId);
      if (i < 0) return ns;
      const at = endOfSubtree(ns, i);
      return rollUp([...ns.slice(0, at), node, ...ns.slice(at)]);
    });
    setEditingId(node.id);
  }

  /* Tab: become a child of the sibling above. Shift+Tab: become the next
     sibling of the parent. Both keep the row in edit mode. */
  function indentNode(id) {
    const n = nodeById.get(id);
    if (!n) return;
    const sibs = byParent.get(n.parentId) || [];
    const prev = sibs[sibs.indexOf(n) - 1];
    if (!prev) return; // nothing above to nest under
    snapshot("indent");
    moveNode(id, prev.id, "inside");
    setEditSeq((s) => s + 1);
  }
  function outdentNode(id) {
    const n = nodeById.get(id);
    if (!n?.parentId) return; // already at the top
    if (n.parentId === focusId) return; // don't escape the zoomed-in root
    snapshot("outdent");
    moveNode(id, n.parentId, "after");
    setEditSeq((s) => s + 1);
  }

  /* Arrow keys walk the rows as they're displayed, skipping collapsed subtrees. */
  function moveEditFocus(fromId, delta) {
    const i = visibleRows.findIndex((r) => r.n.id === fromId);
    const next = visibleRows[i + delta];
    if (next) setEditingId(next.n.id);
  }

  /* Committing an empty title removes the row — that's how a stray new row
     disappears, and how Backspace on an empty row deletes it. */
  function commitEdit(id, text) {
    const n = nodeById.get(id);
    if (!n) return;
    const t = text.trim();
    if (t) { renameNode(id, t); return; }
    if ((byParent.get(id) || []).length) return; // has children — keep the old title
    const prev = visibleRows[visibleRows.findIndex((r) => r.n.id === id) - 1];
    deleteNode(id, n.title === ""); // a row that never got a name isn't worth an undo entry
    if (editingId === id) setEditingId(prev ? prev.n.id : null);
  }

  return {
    focusId, setFocusId, editingId, setEditingId, editSeq,
    byParent, nodeById, progressOf, visibleRows, descendantsOf, zoomOut,
    addNodes, addNode, toggleExpand, deleteNode, toggleDone, setDeadline, reparentNode, moveNode,
    addSiblingAfter, indentNode, outdentNode, moveEditFocus, commitEdit,
  };
}
