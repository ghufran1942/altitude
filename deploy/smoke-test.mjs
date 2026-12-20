// End-to-end checks through nginx: web app, API, WebSocket. Exits 1 on failure.
const base = process.argv[2];
let failed = 0;
const check = (name, ok, detail = "") => {
  console.log(`${ok ? "pass" : "FAIL"} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
};

async function call(method, path, token, body) {
  const res = await fetch(base + path, {
    method,
    headers: {
      ...(body ? { "Content-Type": "application/json" } : {}),
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  let data = text;
  try { data = JSON.parse(text); } catch {}
  return { status: res.status, data, headers: res.headers };
}

// Web app and SPA fallback.
let r = await call("GET", "/");
check("index.html served", r.status === 200 && String(r.data).includes('id="root"'));
check("security headers", r.headers.get("x-frame-options") === "DENY");
r = await call("GET", "/some/deep/link");
check("deep link falls back to the app", r.status === 200 && String(r.data).includes('id="root"'));
r = await call("GET", "/sw.js");
check("service worker is not cached", r.status === 200 && r.headers.get("cache-control") === "no-cache");

// API through the proxy.
const email = `smoke-${Date.now()}@example.com`;
r = await call("POST", "/api/auth/signup", null, { email, password: "smoke-password" });
check("signup", r.status === 201, JSON.stringify(r.data));
r = await call("POST", "/api/auth/login", null, { email, password: "smoke-password" });
check("login", r.status === 200, JSON.stringify(r.data));
const token = r.data.access_token;
r = await call("GET", "/api/auth/me", token);
check("me", r.status === 200 && r.data.email === email);
r = await call("GET", "/api/auth/me");
check("no token is refused", r.status === 401);

// Live sync over the proxied WebSocket.
const ws = new WebSocket(base.replace(/^http/, "ws") + "/api/state/ws");
const messages = [];
const waitFor = (type, ms = 5000) =>
  new Promise((resolve, reject) => {
    const t0 = Date.now();
    const tick = () => {
      const m = messages.find((x) => x.type === type);
      if (m) return resolve(m);
      if (Date.now() - t0 > ms) return reject(new Error(`no ${type} message`));
      setTimeout(tick, 50);
    };
    tick();
  });
ws.onmessage = (ev) => messages.push(JSON.parse(ev.data));
await new Promise((resolve, reject) => { ws.onopen = resolve; ws.onerror = reject; });
ws.send(JSON.stringify({ type: "auth", token }));
try {
  await waitFor("ready");
  check("websocket ready", true);
  r = await call("PUT", "/api/state", token, { data: { hello: "world" }, writer_id: "other-device" });
  check("save workspace", r.status === 200);
  const m = await waitFor("state");
  check("websocket pushes the change", m.data?.hello === "world" && m.writer_id === "other-device");
} catch (e) {
  check("websocket", false, e.message);
}
ws.close();

// Budget.
r = await call("POST", "/api/accounts", token, { name: "Checking" });
check("create account", r.status === 201);
const account = r.data.id;
r = await call("POST", "/api/transactions", token, { account_id: account, date: "2026-01-02", amount_cents: 1234 });
check("create transaction", r.status === 201);
r = await call("GET", "/api/budget/account-totals", token);
check("account totals", r.status === 200 && r.data[0]?.total_cents === 1234, JSON.stringify(r.data));

console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
