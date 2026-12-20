import { cloudEnabled, getSession, refreshSession, request, websocketUrl } from "./api.js";

const LOCAL_KEY = "altitude-app-v2";

// A per-tab id so realtime updates that originate from THIS device can be
// ignored (otherwise we'd echo our own writes back into state).
export const writerId = Math.random().toString(36).slice(2);

/* ---------------- local cache (always used) ---------------- */
export function loadLocal() {
  try {
    const raw = localStorage.getItem(LOCAL_KEY);
    return raw ? JSON.parse(raw) : null;
  } catch {
    return null;
  }
}
export function saveLocal(state) {
  try {
    localStorage.setItem(LOCAL_KEY, JSON.stringify(state));
  } catch (e) {
    console.error("local save failed", e);
  }
}

/* ---------------- cloud (only when signed in) -------------- */
export async function loadCloud(userId) {
  if (!cloudEnabled || !userId) return null;
  try {
    const row = await request("GET", "/state");
    return row?.data ?? null;
  } catch (e) {
    console.error("cloud load failed", e);
    return null;
  }
}

export async function saveCloud(userId, state) {
  if (!cloudEnabled || !userId) return;
  try {
    await request("PUT", "/state", { data: state, writer_id: writerId });
  } catch (e) {
    console.error("cloud save failed", e);
  }
}

// Live changes for this user's workspace. onRemote(data) fires when ANOTHER
// device writes. Reconnects after a drop or a token expiry. Returns an
// unsubscribe function.
export function subscribeCloud(userId, onRemote) {
  if (!cloudEnabled || !userId) return () => {};
  let ws = null;
  let stopped = false;
  let retry = null;
  let delay = 1000;
  let connectedBefore = false;

  const schedule = () => {
    if (stopped) return;
    retry = setTimeout(connect, delay);
    delay = Math.min(delay * 2, 30000);
  };

  async function connect() {
    if (stopped) return;
    const token = getSession()?.access_token;
    if (!token) return;
    ws = new WebSocket(websocketUrl());
    ws.onopen = () => ws.send(JSON.stringify({ type: "auth", token }));
    ws.onmessage = async (ev) => {
      let msg;
      try {
        msg = JSON.parse(ev.data);
      } catch {
        return;
      }
      if (msg.type === "ready") {
        delay = 1000;
        // Changes made while the socket was down are not replayed: load them.
        if (connectedBefore) {
          try {
            const row = await request("GET", "/state");
            if (row?.data && row.writer_id !== writerId) onRemote(row.data);
          } catch (e) {
            console.error("cloud reload failed", e);
          }
        }
        connectedBefore = true;
      } else if (msg.type === "state") {
        if (msg.writer_id === writerId) return; // ignore our own echo
        if (msg.data) onRemote(msg.data);
      } else if (msg.type === "expired" || msg.type === "error") {
        // Get a fresh access token; onclose then reconnects with it.
        await refreshSession();
      }
    };
    ws.onclose = schedule;
  }

  connect();
  return () => {
    stopped = true;
    clearTimeout(retry);
    if (ws) {
      ws.onclose = null;
      ws.close();
    }
  };
}
