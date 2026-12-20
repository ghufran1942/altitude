/* Client for the Altitude backend (backend/README.md lists the API).

   VITE_API_URL sets where the backend is:
     "/"                         same origin: the web app behind nginx
     "https://altitude.example"  a full URL: the native apps
     absent or empty             no backend: local-only mode

   The session (access + refresh token) is kept in localStorage. A request
   that gets 401 refreshes the tokens once and tries again. If the server
   refuses the refresh token, the session ends and onAuthChange listeners get
   null; if the server cannot be reached or fails (5xx), the session stays.

   Tabs share the session through localStorage. The server replaces the
   refresh token at each refresh, so a tab always takes the newest stored
   session before it refreshes, and follows the other tabs' changes. */

const base = (import.meta.env.VITE_API_URL || "").replace(/\/+$/, "");
const configured = import.meta.env.VITE_API_URL != null && import.meta.env.VITE_API_URL !== "";

export const cloudEnabled = configured;

const SESSION_KEY = "altitude-session";
const listeners = new Set();

function readSession() {
  try {
    const raw = localStorage.getItem(SESSION_KEY);
    return raw ? JSON.parse(raw) : null;
  } catch {
    return null;
  }
}

let session = readSession();

function setSession(next) {
  session = next;
  try {
    if (next) localStorage.setItem(SESSION_KEY, JSON.stringify(next));
    else localStorage.removeItem(SESSION_KEY);
  } catch (e) {
    console.error("session save failed", e);
  }
  listeners.forEach((fn) => fn(next));
}

/* Another tab changed the stored session: a refresh, a sign-in or a sign-out. */
function adoptStored() {
  const stored = readSession();
  if ((stored?.refresh_token ?? null) === (session?.refresh_token ?? null)) return false;
  session = stored;
  listeners.forEach((fn) => fn(stored));
  return true;
}

if (typeof window !== "undefined" && window.addEventListener) {
  window.addEventListener("storage", (e) => {
    if (e.key === SESSION_KEY || e.key === null) adoptStored();
  });
}

export function getSession() {
  return session;
}

/** Call fn(session | null) on every sign-in and sign-out. Returns an unsubscribe function. */
export function onAuthChange(fn) {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

export class ApiError extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

async function raw(method, path, body, token) {
  const headers = {};
  if (body !== undefined) headers["Content-Type"] = "application/json";
  if (token) headers.Authorization = `Bearer ${token}`;
  let res;
  try {
    res = await fetch(`${base}/api${path}`, {
      method,
      headers,
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new ApiError(0, "Cannot reach the server.");
  }
  const text = await res.text();
  let data = null;
  if (text) {
    try {
      data = JSON.parse(text);
    } catch {
      data = text;
    }
  }
  if (!res.ok) {
    const message = (data && data.error) || (typeof data === "string" && data) || `Request failed (${res.status}).`;
    throw new ApiError(res.status, message);
  }
  return data;
}

// One refresh at a time: parallel 401s wait for the same refresh.
let refreshing = null;

// Only these answers mean the refresh token itself is no good.
const REFUSED = new Set([400, 401, 403]);

/** Swap the refresh token for new tokens. Returns false if that fails; signs
    out only if the server refuses the token. */
export function refreshSession() {
  if (!refreshing) {
    // Another tab may have refreshed already: its token replaced ours.
    if (adoptStored()) return Promise.resolve(!!session);
    if (!session?.refresh_token) return Promise.resolve(false);
    const token = session.refresh_token;
    refreshing = raw("POST", "/auth/refresh", { refresh_token: token })
      .then((next) => {
        setSession(next);
        return true;
      })
      .catch((e) => {
        // A network error or a server error keeps the session, so the app can
        // try again later.
        if (!REFUSED.has(e.status)) return false;
        // Another tab refreshed while this one was waiting: use its tokens.
        if (adoptStored()) return !!session;
        setSession(null);
        return false;
      })
      .finally(() => {
        refreshing = null;
      });
  }
  return refreshing;
}

/** An authenticated request. */
export async function request(method, path, body) {
  try {
    return await raw(method, path, body, session?.access_token);
  } catch (e) {
    if (e.status !== 401 || !session) throw e;
    if (!(await refreshSession())) {
      // A refused refresh ends the session; a network failure keeps it.
      throw session ? new ApiError(0, "Cannot reach the server.") : e;
    }
    return raw(method, path, body, session?.access_token);
  }
}

export async function signIn(email, password) {
  setSession(await raw("POST", "/auth/login", { email, password }));
}

export async function signOut() {
  const token = session?.refresh_token;
  setSession(null);
  if (token) {
    try {
      await raw("POST", "/auth/logout", { refresh_token: token });
    } catch {
      // The local session is gone either way.
    }
  }
}

/** The WebSocket URL for live workspace changes. */
export function websocketUrl() {
  const origin = base && /^https?:/.test(base) ? base : window.location.origin;
  return origin.replace(/^http/, "ws") + "/api/state/ws";
}
