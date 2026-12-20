/* Client for the Altitude backend (backend/README.md lists the API).

   VITE_API_URL sets where the backend is:
     "/"                         same origin: the web app behind nginx
     "https://altitude.example"  a full URL: the native apps
     absent or empty             no backend: local-only mode

   The session (access + refresh token) is kept in localStorage. A request
   that gets 401 refreshes the tokens once and tries again; if the refresh
   fails, the session ends and onAuthChange listeners get null. */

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

/** Swap the refresh token for new tokens. Returns false and signs out if that fails. */
export function refreshSession() {
  if (!session?.refresh_token) return Promise.resolve(false);
  if (!refreshing) {
    const token = session.refresh_token;
    refreshing = raw("POST", "/auth/refresh", { refresh_token: token })
      .then((next) => {
        setSession(next);
        return true;
      })
      .catch((e) => {
        // A network error keeps the session, so the app can try again later.
        if (e.status === 0) return false;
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
