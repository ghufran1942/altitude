import React, { useEffect, useRef, useState } from "react";
import { getSyncStatus, runSync } from "../../lib/budget/syncStore.js";
import { smallBtn } from "./BudgetForms.jsx";

/* S1-R25, verbatim: YNAB requires this text. */
const DISCLAIMER =
  "We are not affiliated, associated, or in any way officially connected with YNAB or any of its subsidiaries or affiliates. The official YNAB website can be found at https://www.ynab.com. The names YNAB and You Need A Budget, as well as related names, tradenames, marks, trademarks, emblems, and images are registered trademarks of YNAB.";

const REPLACE_LABEL =
  "Delete all accounts, envelopes, category groups, transactions and allocations in Altitude, clear the paycheck account split, then import from YNAB";

/**
 * Starts a YNAB sync, one run at a time. A replace run deletes the whole
 * budget first, so each one needs its own tick: the click that starts a run
 * clears it, whatever the result.
 */
export function SyncPanel({ C, font, onSynced, onToast }) {
  const [status, setStatus] = useState(null);
  const [ticked, setTicked] = useState(false);
  const [busy, setBusy] = useState(false);
  // `busy` disables the controls only at the next render; the ref also stops a
  // second click that comes before it.
  const running = useRef(false);

  const readStatus = async () => setStatus(await getSyncStatus());

  useEffect(() => { readStatus(); }, []);

  const startRun = async (replace) => {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    setTicked(false);
    try {
      onSynced(await runSync({ replace }));
    } catch (e) {
      onToast(e.message);
    }
    // The controls stay disabled until the new status is known.
    try {
      await readStatus();
    } finally {
      running.current = false;
      setBusy(false);
    }
  };

  const canReplace = ticked && !busy;

  return (
    <div style={{ fontFamily: font, fontSize: 13, color: C.ink }}>
      {status && !status.first_sync_done && (
        <div>
          <label style={{ display: "flex", gap: 8, alignItems: "flex-start", marginBottom: 12, lineHeight: 1.5 }}>
            <input type="checkbox" checked={ticked} disabled={busy}
              onChange={(e) => setTicked(e.target.checked)} />
            {REPLACE_LABEL}
          </label>
          <button onClick={() => startRun(true)} disabled={!canReplace}
            style={{ ...smallBtn(C, font), background: C.danger, color: C.accentInk,
              border: `1px solid ${C.danger}`, opacity: canReplace ? 1 : 0.5 }}>
            Replace and sync
          </button>
        </div>
      )}
      {busy && <div role="status" style={{ marginTop: 12, color: C.muted }}>Syncing…</div>}
      <div style={{ marginTop: 16, fontSize: 12, color: C.muted, lineHeight: 1.5 }}>{DISCLAIMER}</div>
    </div>
  );
}
