import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "../../api.js";
import { fmtDeadline } from "../../lib/dates.js";
import { runSync } from "../../lib/budget/syncStore.js";
import { themeFor } from "../../theme/tokens.js";
import { SyncPanel } from "./SyncPanel.jsx";

// vi.fn handles every promise that it returns. The module export hands out a
// derived promise, so that an unhandled rejection of getSyncStatus fails the run.
const getSyncStatus = vi.hoisted(() => vi.fn());
vi.mock("../../lib/budget/syncStore.js", () => ({
  getSyncStatus: () => getSyncStatus().then((status) => status),
  runSync: vi.fn(),
}));

// S1-R25, verbatim.
const DISCLAIMER =
  "We are not affiliated, associated, or in any way officially connected with YNAB or any of its subsidiaries or affiliates. The official YNAB website can be found at https://www.ynab.com. The names YNAB and You Need A Budget, as well as related names, tradenames, marks, trademarks, emblems, and images are registered trademarks of YNAB.";
// R-137
const TICK =
  "Delete all accounts, envelopes, category groups, transactions and allocations in Altitude, clear the paycheck account split, then import from YNAB";

const before = { plan_id: null, plan_name: null, first_sync_done: false, interval_minutes: 30, last_run: null };
const after = { ...before, plan_id: "p1", plan_name: "Home", first_sync_done: true };

function renderPanel(status) {
  getSyncStatus.mockResolvedValue(status);
  const onToast = vi.fn();
  const onSynced = vi.fn();
  const view = render(<SyncPanel C={themeFor(false)} font="sans-serif" onSynced={onSynced} onToast={onToast} />);
  return { ...view, onSynced, onToast, user: userEvent.setup() };
}

const tickBox = () => screen.findByRole("checkbox", { name: TICK });
const replaceButton = () => screen.getByRole("button", { name: "Replace and sync" });

function deferred() {
  let resolve, reject;
  const promise = new Promise((res, rej) => { resolve = res; reject = rej; });
  return { promise, resolve, reject };
}

// Tick and click; the run and the status read after it stay pending until the test ends them.
async function startRun() {
  const run = deferred();
  const read = deferred();
  runSync.mockReturnValue(run.promise);
  const panel = renderPanel(before);
  await panel.user.click(await tickBox());
  expect(getSyncStatus).toHaveBeenCalledTimes(1);
  getSyncStatus.mockReturnValue(read.promise);
  await panel.user.click(replaceButton());
  return { ...panel, run, read };
}

function expectBusy() {
  expect(screen.getByRole("checkbox", { name: TICK })).toBeDisabled();
  expect(screen.getByRole("checkbox", { name: TICK })).not.toBeChecked();
  expect(replaceButton()).toBeDisabled();
  expect(screen.getByText("Syncing…")).toBeInTheDocument();
}

async function expectIdle() {
  await waitFor(() => expect(screen.queryByText("Syncing…")).not.toBeInTheDocument());
  expect(screen.getByRole("checkbox", { name: TICK })).toBeEnabled();
  expect(screen.getByRole("checkbox", { name: TICK })).not.toBeChecked();
  expect(replaceButton()).toBeDisabled();
}

// R-138, R-176 to R-178 (D-53). A fixed past date, so that fmtDeadline gives date and time.
const FINISHED = "2025-03-05T13:30:00Z";
const oneLine = (text) => text.replace(/\s+/g, " ").trim();
const OK = oneLine(`Last sync ${fmtDeadline(FINISHED)}: OK`);
const FAILED = oneLine(`Last sync ${fmtDeadline(FINISHED)}: failed`);
const ERROR = "YNAB HTTP 401 (401 unauthorized): token invalid or revoked";

// The 12 counters have the values n[0] to n[11]; the other SyncReport counters must not be shown.
const fullReport = (n) => ({
  mode: "delta", plan_id: "p1", plan_name: "Report plan", server_knowledge: 90,
  accounts: { upserted: n[0], archived: 91, unknown_types: [] },
  categories: { groups_upserted: n[1], envelopes_upserted: n[2], groups_archived: 92, envelopes_archived: 93 },
  months: { allocations_upserted: n[3], allocations_deleted: 94 },
  transactions: { upserted: n[4], deleted: n[5], skipped: n[6], splits_upserted: n[7], splits_deleted: n[8],
    splits_skipped: n[9], split_sum_mismatches: n[10] },
  rounded_amounts: n[11],
  balance_differences: [],
});
const counterLines = (n) => [
  "Accounts updated", "Category groups updated", "Envelopes updated", "Assigned amounts updated",
  "Transactions updated", "Transactions deleted", "Transactions skipped", "Split parts updated",
  "Split parts deleted", "Split parts skipped", "Split sums that differ", "Amounts rounded",
].map((label, i) => `${label}: ${n[i]}`);
const ONE_TO_12 = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
const ZEROS = Array(12).fill(0);
// The report of the landed skeleton: most counters are absent.
const skeleton = {
  ...fullReport(ZEROS), accounts: { upserted: 3 }, categories: {}, months: {}, transactions: {},
};
const differing = {
  ...skeleton,
  accounts: { upserted: 3, unknown_types: ["cd", "ira"] },
  balance_differences: [
    { account_id: "a2", name: "Visa", altitude_cents: 9900, ynab_cents: 10000 },
    { account_id: "a1", name: "Cash", altitude_cents: -500, ynab_cents: 0 },
  ],
};

const ran = (report, status = "ok", error = null) => ({
  ...after, last_run: { started_at: "2025-03-04T09:15:00Z", finished_at: FINISHED, status, error, report },
});

// Every shown text of the form "<label>: <value>", in document order, one per element.
const lines = (container) => [...container.querySelectorAll("*")]
  .filter((el) => el.children.length === 0)
  .map((el) => oneLine(el.textContent))
  .filter((text) => /:( |$)/.test(text));

const syncButton = () => screen.findByRole("button", { name: "Sync now" });

// R-167: two clicks in one act, so React draws nothing between them.
const clickTwice = (button) => act(async () => { button.click(); button.click(); });

const text = () => oneLine(document.body.textContent);
function expectNoSyncControls() {
  expect(screen.queryByRole("button", { name: "Sync now" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Replace and sync" })).not.toBeInTheDocument();
  expect(screen.queryByRole("checkbox")).not.toBeInTheDocument();
}

// R-174: a failed status read, on mount or after a Sync now run.
const READ_ERROR = "internal error";
async function failOnMount() {
  const read = deferred();
  const panel = renderPanel(read.promise);
  await act(async () => read.reject(new ApiError(500, READ_ERROR)));
  return panel;
}
const failAfterRun = (failure) => async () => {
  if (failure) runSync.mockRejectedValue(failure);
  const panel = renderPanel(after);
  const button = await syncButton();
  const read = deferred();
  getSyncStatus.mockReturnValue(read.promise);
  await panel.user.click(button);
  await act(async () => read.reject(new ApiError(500, READ_ERROR)));
  return panel;
};

beforeEach(() => {
  vi.mocked(getSyncStatus).mockReset();
  vi.mocked(runSync).mockReset().mockResolvedValue({});
});

describe("SyncPanel", () => {
  // R-136, S1-R25, ST-33
  it.each([
    ["before", before],
    ["after", after],
  ])("shows the disclaimer verbatim %s the first sync", async (_when, status) => {
    const { container } = renderPanel(status);
    await waitFor(() => expect(container.textContent.replace(/\s+/g, " ")).toContain(DISCLAIMER));
  });

  // R-137
  it("keeps Replace and sync disabled and sends nothing until the box is ticked", async () => {
    const { user } = renderPanel(before);
    expect(await tickBox()).not.toBeChecked();
    expect(replaceButton()).toBeDisabled();
    await user.click(replaceButton());
    expect(runSync).not.toHaveBeenCalled();
  });

  // R-137
  it("disables Replace and sync again when the tick is cleared", async () => {
    const { user } = renderPanel(before);
    const box = await tickBox();
    await user.click(box);
    expect(replaceButton()).toBeEnabled();
    await user.click(box);
    expect(replaceButton()).toBeDisabled();
    await user.click(replaceButton());
    expect(runSync).not.toHaveBeenCalled();
  });

  // R-137: ticking alone sends nothing; one click sends one replace run.
  it("runs one replace sync on one click after the tick", async () => {
    const { user } = renderPanel(before);
    await user.click(await tickBox());
    expect(runSync).not.toHaveBeenCalled();
    await user.click(replaceButton());
    expect(vi.mocked(runSync).mock.calls).toStrictEqual([[{ replace: true }]]);
  });

  // R-167, R-168, R-169, R-170 (D-50)
  it("stays busy until the status is read again, and reports a successful run once", async () => {
    const report = { mode: "replace", plan_id: "p1" };
    const { user, run, read, onSynced, onToast } = await startRun();
    expectBusy();
    await user.click(replaceButton());
    expect(runSync).toHaveBeenCalledTimes(1);
    expect(getSyncStatus).toHaveBeenCalledTimes(1);
    expect(onSynced).not.toHaveBeenCalled();

    run.resolve(report);
    await waitFor(() => expect(getSyncStatus).toHaveBeenCalledTimes(2));
    expect(onSynced.mock.calls).toStrictEqual([[report]]);
    expectBusy();

    // first_sync_done stays false here, so that the first-sync controls stay to be checked.
    read.resolve(before);
    await expectIdle();
    expect(onSynced).toHaveBeenCalledTimes(1);
    expect(onToast).not.toHaveBeenCalled();
    expect(getSyncStatus).toHaveBeenCalledTimes(2);
    expect(runSync).toHaveBeenCalledTimes(1);
  });

  // R-167 to R-171 (D-50, D-51): a failed run, also a refused one.
  it.each([
    [502, "YNAB HTTP 401 (401 unauthorized): token invalid or revoked"],
    [409, "a sync is already running"],
  ])("toasts once after a failed run (%i) and needs a new tick for the next", async (code, text) => {
    const { user, run, read, onSynced, onToast } = await startRun();
    expectBusy();

    run.reject(new ApiError(code, text));
    await waitFor(() => expect(getSyncStatus).toHaveBeenCalledTimes(2));
    expectBusy();

    read.resolve(before);
    await expectIdle();
    expect(onToast).toHaveBeenCalledTimes(1);
    expect(onToast.mock.calls[0][0]).toBe(text);
    expect(onSynced).not.toHaveBeenCalled();
    expect(getSyncStatus).toHaveBeenCalledTimes(2);
    expect(runSync).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("checkbox", { name: TICK }));
    await user.click(replaceButton());
    expect(vi.mocked(runSync).mock.calls).toStrictEqual([[{ replace: true }], [{ replace: true }]]);
    await waitFor(() => expect(screen.queryByText("Syncing…")).not.toBeInTheDocument());
  });

  // R-167 (D-50)
  it("sends one run for two Replace and sync clicks in the same tick", async () => {
    const { user } = renderPanel(before);
    await user.click(await tickBox());
    await clickTwice(replaceButton());
    expect(vi.mocked(runSync).mock.calls).toStrictEqual([[{ replace: true }]]);
  });

  // R-167
  it("sends one run for two Sync now clicks in the same tick", async () => {
    renderPanel(after);
    await clickTwice(await syncButton());
    expect(vi.mocked(runSync).mock.calls).toStrictEqual([[{ replace: false }]]);
  });

  // R-138
  it("offers no Sync now before the first sync", async () => {
    renderPanel(before);
    await tickBox();
    expect(screen.queryByRole("button", { name: "Sync now" })).not.toBeInTheDocument();
  });

  // R-138, R-176, R-177, R-178
  it.each([
    ["all 12 counters in order", ran(fullReport(ONE_TO_12)), ["Plan: Home", OK, ...counterLines(ONE_TO_12)]],
    ["counters of 0", ran(fullReport(ZEROS)), ["Plan: Home", OK, ...counterLines(ZEROS)]],
    ["no line for an absent counter", ran(skeleton),
      ["Plan: Home", OK, "Accounts updated: 3", "Amounts rounded: 0"]],
    ["unknown types, then balance differences", ran(differing),
      ["Plan: Home", OK, "Accounts updated: 3", "Amounts rounded: 0", "Unknown account types: cd, ira",
        "Balance of Visa: Altitude $99.00, YNAB $100.00", "Balance of Cash: Altitude -$5.00, YNAB $0.00"]],
    ["a failed run without a report", ran(null, "error", ERROR), ["Plan: Home", FAILED, ERROR]],
    ["a failed run with a null error", ran(null, "error"), ["Plan: Home", FAILED]],
    ["no plan name", { ...ran(skeleton), plan_name: null },
      [OK, "Accounts updated: 3", "Amounts rounded: 0"]],
    ["no last run", after, ["Plan: Home"]],
    ["no plan name and no last run", { ...after, plan_name: null }, []],
  ])("shows the plan, the last run and its report: %s", async (_case, status, expected) => {
    const { container } = renderPanel(status);
    expect(await syncButton()).toBeEnabled();
    expect(lines(container)).toStrictEqual(expected);
    // Also finds a text without a colon, which lines() leaves out.
    expect(oneLine(container.textContent).split("Sync now")[0]).toBe(expected.join(""));
    expect(container.textContent).not.toMatch(/null|undefined/);
  });

  // R-138, R-167, R-169, R-170, R-171 (D-50, D-51)
  it.each([
    ["succeeds", null],
    ["fails", new ApiError(502, ERROR)],
    ["is refused", new ApiError(409, "a sync is already running")],
  ])("runs Sync now once, stays busy and shows the new status when the run %s", async (_case, failure) => {
    const run = deferred();
    const read = deferred();
    runSync.mockReturnValue(run.promise);
    const { container, user, onSynced, onToast } = renderPanel(after);
    const button = await syncButton();
    getSyncStatus.mockReturnValue(read.promise);
    await user.click(button);
    const expectSyncing = () => {
      expect(screen.getByRole("button", { name: "Sync now" })).toBeDisabled();
      expect(screen.getByText("Syncing…")).toBeInTheDocument();
    };
    expectSyncing();
    await user.click(button);
    expect(vi.mocked(runSync).mock.calls).toStrictEqual([[{ replace: false }]]);

    const answer = fullReport(ONE_TO_12);
    if (failure) run.reject(failure);
    else run.resolve(answer);
    await waitFor(() => expect(getSyncStatus).toHaveBeenCalledTimes(2));
    expectSyncing();
    expect(onSynced.mock.calls).toStrictEqual(failure ? [] : [[answer]]);

    // The new status differs from the runSync answer.
    read.resolve(failure ? ran(null, "error", failure.message) : ran(skeleton));
    await waitFor(() => expect(screen.queryByText("Syncing…")).not.toBeInTheDocument());
    expect(screen.getByRole("button", { name: "Sync now" })).toBeEnabled();
    expect(lines(container)).toStrictEqual(failure
      ? ["Plan: Home", FAILED, ...(failure.message.includes(": ") ? [failure.message] : [])]
      : ["Plan: Home", OK, "Accounts updated: 3", "Amounts rounded: 0"]);
    if (failure) expect(screen.getByText(failure.message)).toBeInTheDocument();
    expect(onToast.mock.calls.map((call) => call[0])).toStrictEqual(failure ? [failure.message] : []);
    expect(onSynced).toHaveBeenCalledTimes(failure ? 0 : 1);
    expect(runSync).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Sync now" }));
    expect(vi.mocked(runSync).mock.calls).toStrictEqual([[{ replace: false }], [{ replace: false }]]);
    await waitFor(() => expect(screen.queryByText("Syncing…")).not.toBeInTheDocument());
  });

  // R-169
  it("shows Sync now and the data of the new status after the first sync", async () => {
    const { container, user } = renderPanel(before);
    await user.click(await tickBox());
    getSyncStatus.mockResolvedValue(ran(skeleton));
    await user.click(replaceButton());
    expect(await syncButton()).toBeEnabled();
    expect(lines(container)).toStrictEqual(["Plan: Home", OK, "Accounts updated: 3", "Amounts rounded: 0"]);
    // R-168: no tick is carried over to the section below Replace everything.
    await waitFor(() => expect(screen.queryByText("Syncing…")).not.toBeInTheDocument());
    expect(screen.getByRole("checkbox", { name: TICK })).not.toBeChecked();
    expect(replaceButton()).toBeDisabled();
  });

  // R-161 (D-49)
  it("shows Replace everything below Sync now after the first sync only, and needs the tick", async () => {
    const { user } = renderPanel(after);
    const sync = await syncButton();
    const heading = screen.getByRole("heading", { name: "Replace everything" });
    for (const [first, second] of [[sync, heading], [heading, await tickBox()], [heading, replaceButton()]]) {
      expect(first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    }
    expect(replaceButton()).toBeDisabled();
    await user.click(replaceButton());
    expect(runSync).not.toHaveBeenCalled();
    await user.click(await tickBox());
    await user.click(replaceButton());
    expect(vi.mocked(runSync).mock.calls).toStrictEqual([[{ replace: true }]]);
  });

  // R-161
  it("shows no Replace everything heading before the first sync", async () => {
    renderPanel(before);
    await tickBox();
    expect(screen.queryByText("Replace everything")).not.toBeInTheDocument();
  });

  // R-161, R-168
  it("clears the tick on Sync now and sends replace false", async () => {
    const { user } = renderPanel(after);
    await user.click(await tickBox());
    await user.click(await syncButton());
    expect(vi.mocked(runSync).mock.calls).toStrictEqual([[{ replace: false }]]);
    await waitFor(() => expect(screen.queryByText("Syncing…")).not.toBeInTheDocument());
    expect(screen.getByRole("checkbox", { name: TICK })).not.toBeChecked();
    expect(replaceButton()).toBeDisabled();
  });

  // R-167 (D-50)
  it.each([
    ["Sync now", false],
    ["Replace and sync", true],
  ])("disables both buttons and the tick box during a run from %s", async (name, replace) => {
    const run = deferred();
    const read = deferred();
    runSync.mockReturnValue(run.promise);
    const { user } = renderPanel(after);
    await user.click(await tickBox());
    getSyncStatus.mockReturnValue(read.promise);
    await user.click(screen.getByRole("button", { name }));
    const expectBothBusy = () => {
      expectBusy();
      expect(screen.getByRole("button", { name: "Sync now" })).toBeDisabled();
    };
    expectBothBusy();
    await user.click(screen.getByRole("button", { name: "Sync now" }));
    await user.click(replaceButton());
    await act(async () => run.resolve({}));
    expectBothBusy();
    await act(async () => read.resolve(after));
    await expectIdle();
    expect(screen.getByRole("button", { name: "Sync now" })).toBeEnabled();
    expect(vi.mocked(runSync).mock.calls).toStrictEqual([[{ replace }]]);
  });

  // R-167
  it("sends one run for Sync now and Replace and sync clicked in the same tick", async () => {
    const { user } = renderPanel(after);
    await user.click(await tickBox());
    const sync = await syncButton();
    await act(async () => { sync.click(); replaceButton().click(); });
    expect(vi.mocked(runSync).mock.calls).toStrictEqual([[{ replace: false }]]);
  });

  // R-172 (D-50)
  it.each([
    ["onSynced", "resolves", { mode: "delta", plan_id: "p1" }, null],
    ["onToast", "rejects", null, new ApiError(502, ERROR)],
  ])("still calls %s when the run %s after unmount", async (_callback, _end, report, failure) => {
    const run = deferred();
    runSync.mockReturnValue(run.promise);
    const { user, unmount, onSynced, onToast } = renderPanel(after);
    await user.click(await syncButton());
    unmount();
    await act(async () => (failure ? run.reject(failure) : run.resolve(report)));
    expect(onSynced.mock.calls).toStrictEqual(failure ? [] : [[report]]);
    expect(onToast.mock.calls.map((call) => call[0])).toStrictEqual(failure ? [ERROR] : []);
  });

  // R-173 (D-52, S1-R25)
  it("shows Loading until the status is read, then that the sync is not available", async () => {
    const read = deferred();
    const { onToast } = renderPanel(read.promise);
    expect(screen.getByText("Loading…")).toBeInTheDocument();
    expect(text()).toContain(DISCLAIMER);
    expectNoSyncControls();
    await act(async () => read.resolve(null));
    expect(screen.getByText("YNAB sync is not available.")).toBeInTheDocument();
    expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
    expect(text()).toContain(DISCLAIMER);
    expectNoSyncControls();
    expect(onToast).not.toHaveBeenCalled();
  });

  // R-174 (D-52)
  it.each([
    ["on mount", failOnMount, before, [], 0],
    ["after a successful run", failAfterRun(null), after, [], 1],
    ["after a failed run", failAfterRun(new ApiError(502, ERROR)), after, [ERROR], 0],
  ])("shows the error and Try again when the status read fails %s", async (_when, fail, next, runToasts, synced) => {
    const { user, onSynced, onToast } = await fail();
    const reads = getSyncStatus.mock.calls.length;
    const runs = vi.mocked(runSync).mock.calls.length;
    const toasts = () => onToast.mock.calls.map((call) => call[0]);
    const expectFailed = () => {
      expect(screen.getByText(READ_ERROR)).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Try again" })).toBeEnabled();
      expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
      expect(screen.queryByText("Syncing…")).not.toBeInTheDocument();
      expectNoSyncControls();
    };
    expectFailed();
    expect(toasts()).toStrictEqual([...runToasts, READ_ERROR]);

    // The first retry fails too, the second one succeeds.
    for (const [i, succeeds] of [false, true].entries()) {
      const retry = deferred();
      getSyncStatus.mockReturnValue(retry.promise);
      await user.click(screen.getByRole("button", { name: "Try again" }));
      expect(screen.getByText("Loading…")).toBeInTheDocument();
      expectNoSyncControls();
      expect(getSyncStatus).toHaveBeenCalledTimes(reads + i + 1);
      await act(async () => (succeeds ? retry.resolve(next) : retry.reject(new ApiError(500, READ_ERROR))));
      if (!succeeds) expectFailed();
    }
    expect(screen.queryByText(READ_ERROR)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Try again" })).not.toBeInTheDocument();
    expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: TICK })).toBeEnabled();
    if (next.first_sync_done) expect(screen.getByRole("button", { name: "Sync now" })).toBeEnabled();
    expect(toasts()).toStrictEqual([...runToasts, READ_ERROR, READ_ERROR]);
    expect(onSynced).toHaveBeenCalledTimes(synced);
    expect(runSync).toHaveBeenCalledTimes(runs);
  });
});
