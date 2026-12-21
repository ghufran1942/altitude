# Altitude

A focus tool: a Pomodoro timer, a zoomable project hierarchy (Year → Milestone → Project → Task → Micro), and an anti-procrastination toolkit (task-shrink / 2-minute rule, streaks, distraction log, motivational quotes), plus deadlines with reminders, a habit tracker with scheduled times and prayer-time reminders, and a GitHub-style activity heatmap.

It runs three ways from one codebase:

- **Local-only web app** — no accounts, data lives in the browser. Works out of the box.
- **Synced web app (PWA)** — sign in, and your plans sync across every device in real time through your own server. Installable to the home screen on iOS/iPadOS/Android and to the desktop on Windows/macOS.
- **Native apps** — wrapped with Capacitor for real iOS and Android builds (with native local-notification reminders).

The synced setup has three blocks, each in its own container: `frontend/` (nginx with the app), `backend/` (Rust API) and `database/` (PostgreSQL). A cloud server can run a hot standby copy for failover.

---

## 1. Run it locally

Local-only, frontend alone:

```bash
cd frontend
npm install
npm run dev
```

Open the printed URL. With no `VITE_API_URL` set, it starts in **local-only** mode — everything works, data just stays on that device.

With sync, all three blocks in Docker:

```bash
cp deploy/.env.example deploy/.env     # set POSTGRES_PASSWORD and JWT_SECRET, and ALLOW_SIGNUP=true
docker compose -f deploy/compose.yml --env-file deploy/.env up -d --build --wait
```

Open `http://localhost:8080`.

---

## 2. Cross-device sync

Sign in with the **same email and password** on each device, and they share one workspace. The sign-in screen has no sign-up form yet: create users with `altitude-backend create-user` (see `deploy/README.md`), or call `POST /api/auth/signup` when `ALLOW_SIGNUP=true`.

**How sync works:** the whole workspace is stored as one JSON row per user and saved on every change. The backend tells every other signed-in device over a WebSocket, and they update live. It's last-write-wins, which is ideal for a single person on a few devices. Every device also keeps a local copy, so the app still works offline and re-syncs when it reconnects.

**Coming from v1 (Supabase)?** `altitude-backend import-supabase` copies your users, passwords and data. See `backend/README.md`.

---

## 3. Deploy

`deploy/README.md` is the server guide:

- the main server (local), with Docker Compose;
- HTTPS in front of it;
- nightly backups and restore;
- the backup server (cloud) as a hot standby, with failover and failback.

### Install it as an app
- **iPhone / iPad (Safari):** open the URL → Share → **Add to Home Screen**.
- **Android (Chrome) / Windows / macOS (Chrome or Edge):** an **Install** icon appears in the address bar.

It then launches full-screen with its own icon and works offline.

---

## 4. Build the native iOS / Android apps (Capacitor)

The app uses Capacitor 9. Prerequisites:

- **Docker.** The Capacitor CLI needs Node.js 24 or newer, so the `cap` scripts run it in a `node:24` container (`frontend/scripts/node24.sh`). The Node on your machine can stay at 20 or 22. The container keeps its own packages in `frontend/.node24/` and installs them again only when `package-lock.json` changes.
- iOS (macOS only): **Xcode 27** or newer. The app needs iOS 16 or newer.
- Android: **Android Studio 2026.1.4** or newer. The app needs Android 8.0 (API 26) or newer.

Run these in `frontend/`. For sync, set `VITE_API_URL` in `frontend/.env` to your server's public HTTPS address first.

```bash
# generate app icons + splash from resources/ (one-time, and after art changes)
npx capacitor-assets generate

# add a platform (runs a build first)
npm run cap:add:ios       # or: npm run cap:add:android

# after any web change, rebuild + copy into the native project
npm run cap:sync

# open the native IDE to run on a simulator/device or archive for the store
npm run cap:ios           # or: npm run cap:android

# any other Capacitor command, for example:
npm run cap -- doctor
```

`cap:ios` and `cap:android` open the projects with the macOS `open` command, because the IDEs run on your machine, not in Docker.

Notes:
- Set your own bundle id in `capacitor.config.json` (`appId`) before publishing.
- Reminders use **native local notifications** on device (via `@capacitor/local-notifications`) and the browser Notification API on the web — the app picks the right one automatically.
- Reminders on Android are inexact alarms: Android may deliver them a few minutes late while the phone sleeps. The app does not ask for exact alarms (`SCHEDULE_EXACT_ALARM`), so no "Alarms & reminders" settings screen appears.
- `ios/` and `android/` are generated folders and are gitignored by default; commit them if you prefer checking native projects in. A new iOS project uses Swift Package Manager (Capacitor's default since version 8), not CocoaPods.
- Capacitor collects usage data by default. `node24.sh` turns this off in its container (`cap telemetry off`).

---

## Habit schedules, reminders and prayer times

Open **Edit habits** and expand the ⏰ row under any habit to say when it's due:

- **Anytime** — no time, just a daily tick (the default; nothing changes).
- **At a time** — a fixed clock time, e.g. 08:00 every day.
- **With a prayer** — anchored to Tahajjud, Fajr, sunrise, Zuhr, Asr, Maghrib or Isha, with an optional offset ("20 min after Maghrib"). The time is recomputed each day, so it tracks the sun through the year.

Each habit can carry **any number of reminders**, set as offsets from the due time — 30 min before, at the time, 20 min after, or a custom `±minutes`. Marking a habit cancels the rest of that day's reminders for it, and a time that passes unanswered is flagged in amber on the tracker.

### On time, delayed or missed

Every habit is tracked one of two ways, set per habit under **Track** in the same panel:

- **Done or not** — the original single tick. The default for everything except prayers.
- **On time · delayed · missed** — three marks. The default for prayer-anchored habits.

Tapping cycles through them: nothing → 🟢 on time → 🟡 delayed → 🔴 missed → nothing. The marks carry
distinct shapes as well as colours (✓ / ! / ✕) so they don't rely on colour alone, and they show in both
today's list and the three-week grid, which makes a run of late Fajrs obvious at a glance.

What the marks mean elsewhere in the app:

- **Delayed still counts as done** — you prayed, just late — so it keeps your streak and completion rate.
- **Missed does not count as done**, but it does count as *answered*: it stops that day's remaining
  reminders and it breaks the streak. Recording your misses honestly never inflates your numbers.
- The habit analytics grow an **On time** column: a bar showing the green/amber/red split over 90 days,
  and the share of the prayers you did perform that were on time. Habits tracked with a plain tick show `—`.

Switching a habit between the two modes is non-destructive — existing marks are kept and reappear if you
switch back.

### Prayer times

**Prayer times** in the header sets an approximate location. Pick the nearest city — prayer times shift
by well under a minute across a metro area, so Salt Lake City covers West Valley, Sandy and Provo alike.
"Use my location" is optional and snaps to the nearest listed city rather than storing exact coordinates.

Times are computed **on-device** from the sun's position (no network, no API key, nothing about your location leaves the app), and are shown as instants, so they render correctly in whatever timezone the device is in, DST included. You can pick the calculation method (ISNA, Muslim World League, Umm al-Qura, Karachi, Egyptian, Diyanet and others) and the Asr convention (standard or Hanafi) to match your local masjid. Tahajjud is the last third of the night ending at that morning's Fajr.

**Add the five prayers** creates Fajr, Zuhr, Asr, Maghrib and Isha as habits, each already anchored. If you already track them under any common spelling (Zuhr/Dhuhr, Fajr/Fajar…) it anchors those instead of adding duplicates, and it's safe to press twice.

Above roughly 48° latitude the sun may not cross the horizon at all on some dates; there the app follows the nearest latitude where it does (the *aqrab al-bilad* convention) and says so.

### How reminders are delivered

On the **native iOS/Android builds** the next three days of reminders are handed to the OS in advance, so they arrive with the app closed. On the **web** there's no equivalent for a closed tab, so Altitude checks on a timer while it's open and shows anything that came due in the last few minutes. Either way you need to grant notification permission — the habit editor prompts if reminders are set but permission is off.

---

## Project layout

The v2 branch splits the project into three blocks, each deployed on its own:

```
frontend/                React app (Vite, PWA, Capacitor). Run all npm commands here.
  src/
    Root.jsx             auth gate: sign-in screen, local-only mode or the synced app
    Altitude.jsx         AltitudeApp: connects the hooks to the panels and dialogs
    Auth.jsx             sign-in / continue-offline screen
    api.js               backend client: session, token refresh (no VITE_API_URL → local-only mode)
    store.js             local cache + backend load/save + live sync over WebSocket
    notifications.js     web + Capacitor notifications, incl. scheduling reminders ahead
    main.jsx             entry; registers the PWA service worker (web only)
    hooks/               state and logic: useWorkspace (load/save/sync/undo), usePlan,
                         useTimer, useTracking, useReminders, useViewport, ...
    components/          UI, grouped by feature (shell/, timer/, plan/, panels/, dialogs/,
                         habits/, since/, budget/)
    theme/               tokens.js (palettes, fonts) and base.css (shared classes)
    lib/                 pure logic: tree, dates, habits, reminders, prayer times, budget
  scripts/visual/        screenshots in Docker (Playwright) and a pixel comparison
  public/icons/          PWA icons
  resources/             1024 icon + splash sources for capacitor-assets
  Dockerfile             build + nginx image; nginx forwards /api to the backend
backend/                 Rust API (Axum + sqlx): auth, workspace sync, budget, Supabase import
database/
  migrations/            the v2 schema; the backend applies it at start
  legacy-supabase/       the v1 Supabase schema, kept as the source for the data migration
sandbox/                 Ubuntu + PostgreSQL 16 in Docker, for tests
deploy/                  Docker Compose for the main server, smoke test, server guide
affine/                  AFFiNE (notes and documents), same backups
compose.yml              starts deploy/, affine/ and tunnel/ as one Compose project
tunnel/                  Cloudflare Tunnel: public HTTPS for both, no open router port
offsite/                 Copies the backups of both to the cloud server (read-only pull)
```

## Reset your data
Local-only: clear the site's storage in the browser, or run `localStorage.removeItem('altitude-app-v2')` in the console. Synced: delete your row in the `app_state` table of the v2 database.
