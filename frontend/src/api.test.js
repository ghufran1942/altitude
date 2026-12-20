// @vitest-environment node
// api.js is tested without a DOM: the tests supply their own window and localStorage.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

/* api.js reads VITE_API_URL and localStorage when it loads, so every test
   loads a fresh copy after setting them up. fetch is replaced by a script
   of responses. */

function memoryStorage() {
  const m = new Map();
  return {
    getItem: (k) => (m.has(k) ? m.get(k) : null),
    setItem: (k, v) => m.set(k, String(v)),
    removeItem: (k) => m.delete(k),
  };
}

const reply = (status, body) => ({
  ok: status >= 200 && status < 300,
  status,
  text: async () => (body === undefined ? "" : JSON.stringify(body)),
});

const session = (n) => ({
  access_token: `access-${n}`,
  refresh_token: `refresh-${n}`,
  token_type: "Bearer",
  expires_in: 900,
  user: { id: "u1", email: "a@example.com" },
});

let calls;
function scriptFetch(...responses) {
  calls = [];
  globalThis.fetch = vi.fn(async (url, init) => {
    calls.push({ url, method: init.method, auth: init.headers.Authorization, body: init.body && JSON.parse(init.body) });
    const next = responses.shift();
    if (!next) throw new Error(`unexpected fetch ${init.method} ${url}`);
    if (next === "network-error") throw new TypeError("fetch failed");
    return next;
  });
}

async function load(apiUrl = "https://api.test", stored = null) {
  vi.resetModules();
  vi.stubEnv("VITE_API_URL", apiUrl);
  globalThis.localStorage = memoryStorage();
  if (stored) localStorage.setItem("altitude-session", JSON.stringify(stored));
  return import("./api.js");
}

beforeEach(() => {
  calls = [];
});
afterEach(() => {
  vi.unstubAllEnvs();
});

describe("api", () => {
  it("is local-only without VITE_API_URL", async () => {
    const api = await load("");
    expect(api.cloudEnabled).toBe(false);
  });

  it("signs in, stores the session and tells listeners", async () => {
    const api = await load();
    const seen = [];
    api.onAuthChange((s) => seen.push(s?.user?.email ?? null));
    scriptFetch(reply(200, session(1)));
    await api.signIn("a@example.com", "pw");
    expect(calls[0]).toMatchObject({ url: "https://api.test/api/auth/login", method: "POST", body: { email: "a@example.com", password: "pw" } });
    expect(api.getSession().access_token).toBe("access-1");
    expect(JSON.parse(localStorage.getItem("altitude-session")).refresh_token).toBe("refresh-1");
    expect(seen).toEqual(["a@example.com"]);
  });

  it("shows the server's error message on a failed sign-in", async () => {
    const api = await load();
    scriptFetch(reply(401, { error: "wrong email or password" }));
    await expect(api.signIn("a@example.com", "bad")).rejects.toThrow("wrong email or password");
    expect(api.getSession()).toBe(null);
  });

  it("sends the access token", async () => {
    const api = await load("https://api.test", session(1));
    scriptFetch(reply(200, { data: null }));
    await api.request("GET", "/state");
    expect(calls[0]).toMatchObject({ url: "https://api.test/api/state", auth: "Bearer access-1" });
  });

  it("refreshes once on 401 and retries with the new token", async () => {
    const api = await load("https://api.test", session(1));
    scriptFetch(reply(401, { error: "not signed in" }), reply(200, session(2)), reply(200, { ok: 1 }));
    expect(await api.request("GET", "/accounts")).toEqual({ ok: 1 });
    expect(calls.map((c) => c.url)).toEqual([
      "https://api.test/api/accounts",
      "https://api.test/api/auth/refresh",
      "https://api.test/api/accounts",
    ]);
    expect(calls[1].body).toEqual({ refresh_token: "refresh-1" });
    expect(calls[2].auth).toBe("Bearer access-2");
  });

  it("shares one refresh between parallel 401s", async () => {
    const api = await load("https://api.test", session(1));
    scriptFetch(
      reply(401, { error: "x" }), reply(401, { error: "x" }),
      reply(200, session(2)),
      reply(200, [1]), reply(200, [2]),
    );
    await Promise.all([api.request("GET", "/accounts"), api.request("GET", "/envelopes")]);
    expect(calls.filter((c) => c.url.endsWith("/auth/refresh"))).toHaveLength(1);
  });

  it("ends the session when the refresh token is refused", async () => {
    const api = await load("https://api.test", session(1));
    const seen = [];
    api.onAuthChange((s) => seen.push(s));
    scriptFetch(reply(401, { error: "x" }), reply(401, { error: "not signed in" }));
    await expect(api.request("GET", "/state")).rejects.toThrow();
    expect(api.getSession()).toBe(null);
    expect(localStorage.getItem("altitude-session")).toBe(null);
    expect(seen).toEqual([null]);
  });

  it("keeps the session when the server cannot be reached", async () => {
    const api = await load("https://api.test", session(1));
    scriptFetch(reply(401, { error: "x" }), "network-error");
    await expect(api.request("GET", "/state")).rejects.toThrow("Cannot reach the server.");
    expect(api.getSession().refresh_token).toBe("refresh-1");
  });

  it("keeps the session when the refresh gets a server error", async () => {
    const api = await load("https://api.test", session(1));
    scriptFetch(reply(401, { error: "x" }), reply(503, { error: "the server is a read-only standby" }));
    await expect(api.request("GET", "/state")).rejects.toThrow();
    expect(api.getSession().refresh_token).toBe("refresh-1");
    expect(JSON.parse(localStorage.getItem("altitude-session")).refresh_token).toBe("refresh-1");
  });

  it("uses the tokens another tab refreshed instead of its own old ones", async () => {
    const api = await load("https://api.test", session(1));
    // Another tab refreshed: the stored session is newer than this tab's.
    localStorage.setItem("altitude-session", JSON.stringify(session(2)));
    scriptFetch(reply(401, { error: "x" }), reply(200, { ok: 1 }));
    expect(await api.request("GET", "/state")).toEqual({ ok: 1 });
    expect(calls.map((c) => c.url)).toEqual(["https://api.test/api/state", "https://api.test/api/state"]);
    expect(calls[1].auth).toBe("Bearer access-2");
    expect(api.getSession().refresh_token).toBe("refresh-2");
  });

  it("does not sign out when another tab refreshed during its own refresh", async () => {
    const api = await load("https://api.test", session(1));
    globalThis.fetch = vi.fn(async (url) => {
      if (url.endsWith("/auth/refresh")) {
        // The other tab won the race: R1 is gone, R2 is stored.
        localStorage.setItem("altitude-session", JSON.stringify(session(2)));
        return reply(401, { error: "not signed in" });
      }
      return reply(200, { ok: 1 });
    });
    expect(await api.refreshSession()).toBe(true);
    expect(api.getSession().access_token).toBe("access-2");
    expect(localStorage.getItem("altitude-session")).not.toBe(null);
  });

  it("signs out locally even if the server is down", async () => {
    const api = await load("https://api.test", session(1));
    scriptFetch("network-error");
    await api.signOut();
    expect(calls[0]).toMatchObject({ url: "https://api.test/api/auth/logout", body: { refresh_token: "refresh-1" } });
    expect(api.getSession()).toBe(null);
  });

  it("builds the WebSocket URL from a full API URL", async () => {
    const api = await load("https://api.test/");
    expect(api.websocketUrl()).toBe("wss://api.test/api/state/ws");
  });

  it("builds the WebSocket URL from the page origin for VITE_API_URL=/", async () => {
    const api = await load("/");
    globalThis.window = { location: { origin: "http://localhost:5173" } };
    expect(api.websocketUrl()).toBe("ws://localhost:5173/api/state/ws");
    delete globalThis.window;
  });
});

describe("budgetStore", () => {
  async function store() {
    await load("https://api.test", session(1));
    return import("./lib/budget/budgetStore.js");
  }

  it("maps each call to its endpoint", async () => {
    const s = await store();
    scriptFetch(
      reply(200, []), reply(201, { id: "a1" }), reply(200, { id: "a1" }),
      reply(200, []), reply(200, []), reply(200, []),
      reply(200, []), reply(200, []), reply(204),
      reply(200, { deleted: 3 }), reply(200, null), reply(200, { id: "p1" }),
    );
    await s.listAccounts("u1");
    await s.createAccount("u1", { name: "Checking" });
    await s.updateAccount("a1", { name: "Main" });
    await s.listMonth("u1", "2026-01");
    await s.listStarting("u1");
    await s.accountRowsThrough("u1", "a1", "2026-01-31");
    await s.monthlyTotals("u1");
    await s.accountTotals("u1");
    await s.deleteTransaction("t1");
    expect(await s.deleteAccountTransactions("u1", "a1")).toBe(3);
    expect(await s.getPaycheck("u1")).toBe(null);
    await s.savePaycheck("u1", { payee: "", pay_days: [{ day: 1 }] });

    expect(calls.map((c) => `${c.method} ${c.url.replace("https://api.test/api", "")}`)).toEqual([
      "GET /accounts",
      "POST /accounts",
      "PATCH /accounts/a1",
      "GET /transactions?month=2026-01",
      "GET /transactions?kind=starting",
      "GET /transactions?account_id=a1&through=2026-01-31",
      "GET /budget/monthly-totals",
      "GET /budget/account-totals",
      "DELETE /transactions/t1",
      "DELETE /accounts/a1/transactions",
      "GET /paycheck",
      "PUT /paycheck",
    ]);
    expect(calls[11].body).toEqual({ payee: "Paycheck", start_date: null, pay_days: [{ day: 1 }], splits: [] });
  });

  it("imports in chunks and adds up the counts", async () => {
    const s = await store();
    const rows = Array.from({ length: 5 }, (_, i) => ({ import_hash: `h${i}` }));
    scriptFetch(reply(200, { inserted: 2, skipped: 0 }), reply(200, { inserted: 1, skipped: 1 }), reply(200, { inserted: 0, skipped: 1 }));
    expect(await s.importTransactions("u1", rows, 2)).toEqual({ inserted: 3, skipped: 2 });
    expect(calls.map((c) => c.body.rows.length)).toEqual([2, 2, 1]);
  });

  it("returns existing hashes as a Set", async () => {
    const s = await store();
    expect(await s.existingHashes("u1", [])).toEqual(new Set());
    scriptFetch(reply(200, { hashes: ["h1"] }));
    expect(await s.existingHashes("u1", ["h1", "h2"])).toEqual(new Set(["h1"]));
  });

  it("throws with the server's message", async () => {
    const s = await store();
    scriptFetch(reply(400, { error: "unknown reference" }));
    await expect(s.createTransaction("u1", {})).rejects.toThrow("unknown reference");
  });
});
