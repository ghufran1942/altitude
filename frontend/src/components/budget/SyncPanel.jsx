import React, { useEffect, useRef, useState } from "react";
import { getSyncStatus, runSync } from "../../lib/budget/syncStore.js";
import { money } from "../../lib/budget/money.js";
import { fmtDeadline } from "../../lib/dates.js";
import { smallBtn } from "./BudgetForms.jsx";

/* S1-R25, verbatim: YNAB requires this text. */
const DISCLAIMER =
  "We are not affiliated, associated, or in any way officially connected with YNAB or any of its subsidiaries or affiliates. The official YNAB website can be found at https://www.ynab.com. The names YNAB and You Need A Budget, as well as related names, tradenames, marks, trademarks, emblems, and images are registered trademarks of YNAB.";

const REPLACE_LABEL =
  "Delete all accounts, envelopes, category groups, transactions and allocations in Altitude, clear the paycheck account split, then import from YNAB";

/* The report of a run as text lines. A stored report can lack counters; an
   absent one gets no line, because a 0 would say that the area was synced. */
function reportLines(report) {
  const { accounts = {}, categories = {}, months = {}, transactions = {} } = report;
  const counters = [
    ["Accounts updated", accounts.upserted],
    ["Category groups updated", categories.groups_upserted],
    ["Envelopes updated", categories.envelopes_upserted],
    ["Assigned amounts updated", months.allocations_upserted],
    ["Transactions updated", transactions.upserted],
    ["Transactions deleted", transactions.deleted],
    ["Transactions skipped", transactions.skipped],
    ["Split parts updated", transactions.splits_upserted],
    ["Split parts deleted", transactions.splits_deleted],
    ["Split parts skipped", transactions.splits_skipped],
    ["Split sums that differ", transactions.split_sum_mismatches],
    ["Amounts rounded", report.rounded_amounts],
  ];
  const counterLines = counters.filter(([, n]) => n != null).map(([label, n]) => `${label}: ${n}`);
  const types = accounts.unknown_types ?? [];
  const typeLines = types.length > 0 ? [`Unknown account types: ${types.join(", ")}`] : [];
  const balanceLines = (report.balance_differences ?? []).map((d) =>
    `Balance of ${d.name}: Altitude ${money(d.altitude_cents)}, YNAB ${money(d.ynab_cents)}`);
  return [...counterLines, ...typeLines, ...balanceLines];
}

/** The time, result, error text and report of the last run. */
function LastRun({ C, run }) {
  const failed = run.status === "error";
  return (
    <div style={{ lineHeight: 1.5 }}>
      <div>{`Last sync ${fmtDeadline(run.finished_at)}: ${failed ? "failed" : "OK"}`}</div>
      {failed && run.error && <div style={{ color: C.danger }}>{run.error}</div>}
      {run.report && reportLines(run.report).map((line, i) => <div key={i}>{line}</div>)}
    </div>
  );
}

/**
 * Starts a YNAB sync, one run at a time. A replace run deletes the whole
 * budget first, so each one needs its own tick: the click that starts a run
 * clears it, whatever the result.
 */
export function SyncPanel({ C, font, onSynced, onToast }) {
  // The last status read: null while the first one or a retry is pending, then
  // { status } or { error }. `status` is null when the server offers no sync.
  const [read, setRead] = useState(null);
  const [ticked, setTicked] = useState(false);
  const [busy, setBusy] = useState(false);
  // `busy` disables the controls only at the next render; the ref also stops a
  // second click that comes before it.
  const running = useRef(false);
  // A run can end after the panel is closed: it still reports its result, but
  // sets no state.
  const mounted = useRef(false);

  const readStatus = async () => {
    try {
      const status = await getSyncStatus();
      if (mounted.current) setRead({ status });
    } catch (e) {
      if (mounted.current) setRead({ error: e.message });
      onToast(e.message);
    }
  };

  useEffect(() => {
    mounted.current = true;
    readStatus();
    return () => { mounted.current = false; };
  }, []);

  const retryRead = () => {
    setRead(null);
    readStatus();
  };

  const startRun = async (replace) => {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    setTicked(false);
    try {
      // Only a rejected runSync is a failed run: an error thrown by onSynced
      // gets no toast and goes on to the caller.
      await runSync({ replace }).then(
        (report) => { onSynced(report); },
        (e) => { onToast(e.message); },
      );
    } finally {
      // The controls stay disabled until the new status is known.
      try {
        await readStatus();
      } finally {
        running.current = false;
        if (mounted.current) setBusy(false);
      }
    }
  };

  const status = read?.status;
  const canReplace = ticked && !busy;
  const replaceControls = (
    <>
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
    </>
  );

  return (
    <div style={{ fontFamily: font, fontSize: 13, color: C.ink }}>
      {read === null && <div style={{ color: C.muted }}>Loading…</div>}
      {read?.error != null && (
        <div>
          <div style={{ color: C.danger, marginBottom: 12, lineHeight: 1.5 }}>{read.error}</div>
          <button onClick={retryRead} style={smallBtn(C, font)}>Try again</button>
        </div>
      )}
      {status === null && <div>YNAB sync is not available.</div>}
      {status && !status.first_sync_done && <div>{replaceControls}</div>}
      {status && status.first_sync_done && (
        <div>
          {status.plan_name != null && <div style={{ lineHeight: 1.5 }}>{`Plan: ${status.plan_name}`}</div>}
          {status.last_run && <LastRun C={C} run={status.last_run} />}
          <button onClick={() => startRun(false)} disabled={busy}
            style={{ ...smallBtn(C, font), marginTop: 12, opacity: busy ? 0.5 : 1 }}>
            Sync now
          </button>
          <h3 style={{ margin: "20px 0 8px", fontSize: 13, fontWeight: 700 }}>Replace everything</h3>
          {replaceControls}
        </div>
      )}
      {busy && <div role="status" style={{ marginTop: 12, color: C.muted }}>Syncing…</div>}
      <div style={{ marginTop: 16, fontSize: 12, color: C.muted, lineHeight: 1.5 }}>{DISCLAIMER}</div>
    </div>
  );
}
