import { beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError, request } from "../../api.js";
import { getSyncStatus, runSync } from "./syncStore.js";

// R-135 (D-23): the sync store over GET and POST /sync/ynab. `request` adds the /api prefix.

vi.mock("../../api.js", async (importOriginal) => ({
  ...(await importOriginal()),
  request: vi.fn(),
}));

const status = {
  plan_id: "p1",
  plan_name: "Home",
  first_sync_done: true,
  interval_minutes: 30,
  last_run: null,
};
// R-135 passes the report through; it does not read its fields.
const report = { marker: "report", transactions: { upserted: 3 } };

// The one request that was sent, as [method, path, body].
const sent = () => {
  expect(request).toHaveBeenCalledTimes(1);
  const [method, path, body] = request.mock.calls[0];
  return [method, path, body];
};

const failure = (promise) =>
  promise.then(
    (value) => {
      throw new Error(`resolved with ${JSON.stringify(value)}`);
    },
    (error) => error,
  );

beforeEach(() => {
  vi.mocked(request).mockReset();
});

describe("getSyncStatus", () => {
  it("gets /sync/ynab without a body and returns the status", async () => {
    request.mockResolvedValue(status);
    expect(await getSyncStatus()).toStrictEqual(status);
    expect(sent()).toStrictEqual(["GET", "/sync/ynab", undefined]);
  });

  it("returns null on a 404", async () => {
    request.mockRejectedValue(new ApiError(404, "not found"));
    expect(await getSyncStatus()).toBeNull();
    expect(sent()).toStrictEqual(["GET", "/sync/ynab", undefined]);
  });

  it.each([
    [0, "Cannot reach the server."],
    [401, "not signed in"],
    [500, "internal error"],
    [502, "YNAB request failed: 401 401 unauthorized"],
  ])("throws an Error with the server text on status %i", async (code, text) => {
    request.mockRejectedValue(new ApiError(code, text));
    const error = await failure(getSyncStatus());
    expect(error).toBeInstanceOf(Error);
    expect(error.message).toBe(text);
  });
});

describe("runSync", () => {
  // The server accepts only {} or {"replace": <bool>} (routes/sync.rs, requested_mode).
  it.each([true, false])("posts {replace: %s} and returns the report", async (replace) => {
    request.mockResolvedValue(report);
    expect(await runSync({ replace })).toStrictEqual(report);
    expect(sent()).toStrictEqual(["POST", "/sync/ynab", { replace }]);
  });

  // A 404 is null only for the status; a run that gets it has failed.
  it.each([
    [0, "Cannot reach the server."],
    [404, "not found"],
    [409, "a sync is already running"],
    [502, "YNAB request failed: 429 429 too_many_requests"],
    [503, "the server is a read-only standby"],
  ])("throws an Error with the server text on status %i, sending once", async (code, text) => {
    request.mockRejectedValue(new ApiError(code, text));
    const error = await failure(runSync({ replace: false }));
    expect(error).toBeInstanceOf(Error);
    expect(error.message).toBe(text);
    expect(request).toHaveBeenCalledTimes(1);
  });
});
