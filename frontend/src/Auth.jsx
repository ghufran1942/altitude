import React, { useState } from "react";
import { signIn } from "./api.js";
import { fonts, palettes } from "./theme/tokens.js";

/* Sign-in gate. On success, Root's onAuthStateChange takes over.
   "Continue offline" drops straight into local-only mode. */
export default function Auth({ onLocal }) {
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState(null);

  const C = palettes.dark;
  const font = fonts.body;
  const input = {
    width: "100%", padding: "11px 13px", borderRadius: 9, fontSize: 14, marginBottom: 10,
    border: `1px solid ${C.border}`, background: "#0F1720", color: C.ink, fontFamily: font,
    boxSizing: "border-box",
  };

  async function submit() {
    setErr(null);
    if (!email || !password) { setErr("Enter an email and password."); return; }
    setBusy(true);
    try {
      await signIn(email, password);
      // Root's auth listener will swap to the app.
    } catch (e) {
      setErr(e.message || "Something went wrong.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div style={{ minHeight: "100vh", background: C.bg, color: C.ink, fontFamily: font,
      display: "flex", alignItems: "center", justifyContent: "center", padding: 20 }}>
      <style>{`::placeholder { color: ${C.muted}; opacity: .7 }
        input:focus-visible, button:focus-visible { outline: 2px solid ${C.accent}; outline-offset: 2px }`}</style>
      <div style={{ width: "100%", maxWidth: 380 }}>
        <div style={{ fontFamily: "'Archivo', sans-serif", fontWeight: 800, fontSize: 32, letterSpacing: "-0.02em", marginBottom: 22 }}>
          ALTITUDE
        </div>

        <div style={{ background: C.surface, border: `1px solid ${C.border}`, borderRadius: 14, padding: 20 }}>
          <input type="email" placeholder="you@email.com" value={email} autoComplete="email"
            onChange={(e) => setEmail(e.target.value)} style={input} />
          <input type="password" placeholder="Password" value={password}
            autoComplete="current-password"
            onChange={(e) => setPassword(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && submit()} style={input} />

          {err && <div style={{ color: C.danger, fontSize: 13, marginBottom: 10 }}>{err}</div>}

          <button disabled={busy} onClick={submit}
            style={{ width: "100%", padding: "11px", borderRadius: 9, cursor: busy ? "wait" : "pointer",
              fontFamily: font, fontWeight: 700, fontSize: 14, border: `1px solid ${C.accent}`,
              background: C.accent, color: C.accentInk, marginBottom: 12 }}>
            {busy ? "…" : "Sign in"}
          </button>

          <button onClick={onLocal}
            style={{ width: "100%", padding: "10px", borderRadius: 9, cursor: "pointer",
              fontFamily: font, fontWeight: 600, fontSize: 13, border: `1px solid ${C.border}`,
              background: "transparent", color: C.muted }}>
            Continue offline (local only)
          </button>
        </div>
      </div>
    </div>
  );
}
