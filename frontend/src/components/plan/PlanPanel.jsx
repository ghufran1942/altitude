import React, { useCallback, useState } from "react";
import { Modal } from "../Modal.jsx";
import { NodeRow } from "../NodeRow.jsx";
import { QuickAdd } from "../QuickAdd.jsx";
import { DeadlineModal, MoveModal, ShrinkModal } from "../TaskModals.jsx";
import { useOutsideClick } from "../../hooks/useOutsideClick.js";
import { useTreeDrag } from "../../hooks/useTreeDrag.js";
import { INDENT } from "../../lib/constants.js";

/* The plan tree panel: zoom, undo/redo, quick add, the rows with their
   keyboard editing, and the dialogs a row opens. ws comes from useWorkspace,
   plan from usePlan. */
export function PlanPanel({ C, font, display, ws, plan, addRef, isPhone, isNarrow, phoneVisible,
  notifState, onEnableReminders }) {
  const { nodes, activeTaskId, setActiveTaskId, undo, redo } = ws;
  const { focusId, setFocusId, editingId, setEditingId, editSeq, byParent, nodeById, progressOf,
    visibleRows, descendantsOf, zoomOut, addNodes, addNode, toggleExpand, deleteNode, toggleDone,
    setDeadline, reparentNode, addSiblingAfter, indentNode, outdentNode, moveEditFocus,
    commitEdit } = plan;
  const { dragId, dropAt, startDrag } = useTreeDrag(plan, ws);

  const [openMenuId, setOpenMenuId] = useState(null);
  const [addChildTo, setAddChildTo] = useState(null);
  const [shrinkTarget, setShrinkTarget] = useState(null);
  const [deadlineTarget, setDeadlineTarget] = useState(null);
  const [moveTarget, setMoveTarget] = useState(null);
  const [confirmDelete, setConfirmDelete] = useState(null);
  const closeMenu = useCallback(() => setOpenMenuId(null), []);
  useOutsideClick(!!openMenuId, closeMenu);

  return (
    <section className="card" aria-label="Plan" style={{ padding: isNarrow ? 14 : 22, minHeight: 500, minWidth: 0, overflowX: "hidden",
      ...(isPhone ? { display: phoneVisible ? "block" : "none" } : {}) }}>
      <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 12, minHeight: 32 }}>
        {!focusId && (
          <h2 style={{ margin: 0, fontFamily: display, fontWeight: 700, fontSize: 15 }}>Plan</h2>
        )}
        {focusId && (
          <button onClick={zoomOut} title="Back up one level (Esc)"
            className="btn" style={{ padding: "6px 12px", minWidth: 0, overflow: "hidden",
              textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
            ◀ {nodeById.get(nodeById.get(focusId)?.parentId)?.title ?? "All plans"}
          </button>
        )}
        <div style={{ marginLeft: "auto", display: "flex", gap: 6 }}>
          {ws.undoLabel && (
            <button onClick={undo} title="Undo (⌘Z)"
              className="btn" style={{ padding: "6px 10px", fontSize: 12, color: C.muted }}>
              ↶ Undo {ws.undoLabel}
            </button>
          )}
          {ws.canRedo && (
            <button onClick={redo} title="Redo (⇧⌘Z)" aria-label="Redo"
              className="btn" style={{ padding: "6px 10px", fontSize: 12, color: C.muted }}>↷</button>
          )}
        </div>
      </div>

      <QuickAdd inputRef={addRef} C={C} font={font} compact={isNarrow}
        placeholder="New item — type and press Enter"
        onAdd={(t) => addNode(focusId, t)}
        onAddHeading={(t) => addNode(focusId, t, "heading")} />

      {visibleRows.length === 0 && (
        <div style={{ color: C.muted, fontSize: 14, padding: "24px 4px", lineHeight: 1.6 }}>
          Nothing here yet. Add an item above — one line is enough, and you can
          nest it as deep as you like later.
        </div>
      )}
      <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
        {visibleRows.map(({ n, depth }) => (
          <React.Fragment key={n.id}>
            <NodeRow n={n} C={C} font={font} depth={depth}
              hasKids={(byParent.get(n.id) || []).length > 0}
              p={progressOf(n.id)}
              isActive={n.id === activeTaskId}
              remindersOn={notifState === "granted"}
              compact={isNarrow}
              dragging={dragId === n.id}
              dropPos={dropAt && dropAt.id === n.id ? dropAt.pos : null}
              onDragStart={(e) => startDrag(n.id, e)}
              editing={editingId === n.id}
              editSeq={editSeq}
              onStartEdit={() => setEditingId(n.id)}
              onCommitEdit={(text) => { commitEdit(n.id, text); if (editingId === n.id) setEditingId(null); }}
              onEditKey={(e, text) => {
                const has = !!text.trim();
                if ((e.metaKey || e.ctrlKey) && e.key === "Enter") { e.preventDefault(); commitEdit(n.id, text); toggleDone(n.id); return; }
                if (e.metaKey || e.ctrlKey) return; // leave native text editing alone
                if (e.key === "Enter") {
                  e.preventDefault(); commitEdit(n.id, text);
                  has ? addSiblingAfter(n.id) : setEditingId(null); // Enter on a blank row ends the run
                } else if (e.key === "Tab") {
                  e.preventDefault();
                  if (!has) return; // nothing to indent — the blank row is about to vanish
                  commitEdit(n.id, text);
                  e.shiftKey ? outdentNode(n.id) : indentNode(n.id);
                } else if (e.key === "Escape") {
                  e.preventDefault(); commitEdit(n.id, text); setEditingId(null);
                } else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
                  e.preventDefault(); commitEdit(n.id, text);
                  if (has) moveEditFocus(n.id, e.key === "ArrowDown" ? 1 : -1);
                } else if (e.key === "Backspace" && !text) {
                  e.preventDefault(); commitEdit(n.id, ""); // deletes the row, focus falls to the one above
                }
              }}
              menuOpen={openMenuId === n.id}
              onToggleMenu={(e) => { e.stopPropagation(); setOpenMenuId(openMenuId === n.id ? null : n.id); }}
              onZoomIn={() => { setOpenMenuId(null); setFocusId(n.id); }}
              onToggleExpand={(deep) => toggleExpand(n.id, deep)}
              onAddChild={() => { setOpenMenuId(null); setAddChildTo(addChildTo === n.id ? null : n.id); }}
              onToggle={() => toggleDone(n.id)}
              onRequestDelete={() => { setOpenMenuId(null); setConfirmDelete(n); }}
              onActivate={() => { setOpenMenuId(null); setActiveTaskId(n.id === activeTaskId ? null : n.id); }}
              onShrink={() => { setOpenMenuId(null); setShrinkTarget(n); }}
              onSetDeadline={() => { setOpenMenuId(null); setDeadlineTarget(n); }}
              onMove={() => { setOpenMenuId(null); setMoveTarget(n); }} />
            {addChildTo === n.id && (
              <div style={{ marginLeft: Math.min(depth + 1, isNarrow ? 4 : 12) * (isNarrow ? 10 : INDENT) }}>
                <QuickAdd C={C} font={font} autoFocus compact={isNarrow}
                  placeholder={`New item under “${n.title}” — Enter to add, Esc to close`}
                  onAdd={(t) => addNode(n.id, t)}
                  onAddHeading={(t) => addNode(n.id, t, "heading")}
                  onEscape={() => setAddChildTo(null)} />
              </div>
            )}
          </React.Fragment>
        ))}
      </div>

      {shrinkTarget && (
        <ShrinkModal C={C} font={font} task={shrinkTarget} onClose={() => setShrinkTarget(null)}
          onAdd={(titles) => {
            addNodes(shrinkTarget.id, titles);
            setShrinkTarget(null);
            setFocusId(shrinkTarget.id);
          }} />
      )}

      {deadlineTarget && (
        <DeadlineModal C={C} font={font} node={deadlineTarget} onClose={() => setDeadlineTarget(null)}
          onSave={(iso) => { setDeadline(deadlineTarget.id, iso); setDeadlineTarget(null); }}
          onRemove={() => { setDeadline(deadlineTarget.id, null); setDeadlineTarget(null); }}
          notifState={notifState} onEnableReminders={onEnableReminders} />
      )}

      {moveTarget && (
        <MoveModal C={C} font={font} node={moveTarget} nodes={nodes} descendantsOf={descendantsOf}
          onClose={() => setMoveTarget(null)}
          onMove={(pid) => { reparentNode(moveTarget.id, pid); setMoveTarget(null); }} />
      )}

      {confirmDelete && (
        <Modal C={C} title="Delete this item?" onClose={() => setConfirmDelete(null)}>
          <div style={{ fontSize: 14, lineHeight: 1.6, marginBottom: 18 }}>
            “{confirmDelete.title}” and everything nested under it will be removed. This can't be undone.
          </div>
          <div style={{ display: "flex", gap: 8, justifyContent: "flex-end" }}>
            <button className="btn" onClick={() => setConfirmDelete(null)}>Keep it</button>
            <button className="btn" style={{ background: C.danger, borderColor: C.danger, color: "#fff" }}
              onClick={() => { deleteNode(confirmDelete.id); setConfirmDelete(null); }}>Delete</button>
          </div>
        </Modal>
      )}
    </section>
  );
}
