import React, { useEffect, useState } from "react";
import { cloudEnabled, getSession, onAuthChange, signOut as apiSignOut } from "./api.js";
import { AltitudeApp } from "./Altitude.jsx";
import Auth from "./Auth.jsx";
import { fonts, palettes } from "./theme/tokens.js";

/* ============================================================
   Root — auth gate. Decides between the sign-in screen, local-only
   mode, and the signed-in synced app.
   ============================================================ */
export default function Root() {
  const [mode, setMode] = useState("loading"); // loading | auth | local | app
  const [session, setSession] = useState(null);

  useEffect(() => {
    if (!cloudEnabled) { setMode("local"); return; }
    const current = getSession();
    setSession(current);
    setMode(current ? "app" : "auth");
    // A token refresh also fires this: keep the mode unless the session ended.
    return onAuthChange((s) => {
      setSession(s);
      setMode((m) => (s ? (m === "local" ? m : "app") : m === "local" ? m : "auth"));
    });
  }, []);

  async function signOut() {
    if (cloudEnabled) await apiSignOut();
    setMode("auth");
  }

  if (mode === "loading")
    return (
      <div style={{ minHeight: "100vh", background: palettes.dark.bg, color: palettes.dark.muted,
        fontFamily: fonts.body, display: "flex", alignItems: "center", justifyContent: "center" }}>
        Loading…
      </div>
    );
  if (mode === "auth") return <Auth onLocal={() => setMode("local")} />;

  const userId = mode === "app" ? session?.user?.id ?? null : null;
  return (
    <AltitudeApp
      userId={userId}
      syncOn={mode === "app" && cloudEnabled}
      accountEmail={session?.user?.email}
      onSignOut={signOut}
      onGoOnline={() => setMode("auth")}
    />
  );
}
