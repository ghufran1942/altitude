import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "../../api.js";
import { getSyncStatus, runSync } from "../../lib/budget/syncStore.js";
import { themeFor } from "../../theme/tokens.js";
import { SyncPanel } from "./SyncPanel.jsx";

vi.mock("../../lib/budget/syncStore.js", () => ({ getSyncStatus: vi.fn(), runSync: vi.fn() }));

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
});
