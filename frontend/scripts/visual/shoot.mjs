// Screenshots of the built app in fixed scenarios, for visual comparison.
// Runs inside the Playwright Docker image (see run.sh).
//   node shoot.mjs <baseURL> <outDir>
import { chromium } from "playwright";
import fs from "node:fs";

const [base, outDir] = process.argv.slice(2);
fs.mkdirSync(outDir, { recursive: true });

const day = "2026-03-18";
const state = (extra = {}) => ({
  nodes: [
    { id: "y", parentId: null, title: "2026", done: false, expanded: true },
    { id: "m1", parentId: "y", title: "Ship Altitude v2", done: false, expanded: true },
    { id: "t1", parentId: "m1", title: "Split the frontend", done: true, doneAt: `${day}T09:00:00Z` },
    { id: "t2", parentId: "m1", title: "Write the runbook", done: false, deadline: "2026-03-19T09:00:00Z" },
    { id: "h1", parentId: "m1", title: "Later", done: false, type: "heading" },
    { id: "t3", parentId: "h1", title: "Native builds", done: false },
    { id: "m2", parentId: "y", title: "Health", done: false },
    { id: "m3", parentId: null, title: "Overdue thing", done: false, deadline: "2026-03-17T09:00:00Z" },
  ],
  sessions: [{ ts: Date.parse(`${day}T08:00:00Z`), dateKey: day, taskId: "t1", minutes: 25 }],
  completions: ["2026-03-16", "2026-03-17", day],
  distractions: [{ id: "d1", ts: Date.parse(`${day}T08:30:00Z`), text: "Check email" }],
  activeTaskId: "t2",
  habits: [
    { id: "hb-move", name: "Move", icon: "🏃", order: 0, active: true, createdAt: "2026-03-01" },
    { id: "hb-read", name: "Read", icon: "📖", order: 1, active: true, createdAt: "2026-03-01" },
  ],
  habitLog: { "2026-03-17": { "hb-move": true }, [day]: { "hb-read": true } },
  sinceItems: [{ id: "s1", name: "No sugar", icon: "🍬", order: 0, active: true, kind: "reset", createdAt: "2026-01-01" }],
  sinceLog: { s1: ["2026-02-01"] },
  ...extra,
});

const menu = (p) => p.getByRole("button", { name: "Menu" }).click();

// [name, viewport, saved state, steps]
const scenarios = [
  ["desktop-light", { width: 1280, height: 900 }, state(), []],
  ["desktop-dark", { width: 1280, height: 900 }, state({ dark: true }), []],
  ["desktop-row-menu", { width: 1280, height: 900 }, state(), [(p) => p.locator('[data-node-id="t2"] >> text=⋯').click()]],
  ["desktop-settings", { width: 1280, height: 900 }, state(), [menu, (p) => p.getByRole("button", { name: "Timer settings" }).click()]],
  ["desktop-deadlines", { width: 1280, height: 900 }, state({ dark: true }), [(p) => p.getByRole("button", { name: /^Deadlines/ }).click()]],
  ["desktop-log", { width: 1280, height: 900 }, state(), [menu, (p) => p.getByRole("button", { name: /^Distraction log/ }).click()]],
  ["desktop-stats", { width: 1280, height: 900 }, state(), [menu, (p) => p.getByRole("button", { name: "Stats" }).click()]],
  ["desktop-menu", { width: 1280, height: 900 }, state(), [menu]],
  ["desktop-habit-dialog", { width: 1280, height: 900 }, state(), [(p) => p.getByRole("button", { name: "Edit habits" }).click()]],
  ["desktop-prayer-dialog", { width: 1280, height: 900 }, state({ dark: true }), [(p) => p.getByRole("button", { name: /^Prayer times/ }).click()]],
  ["desktop-since", { width: 1280, height: 900 }, state(), [(p) => p.getByRole("button", { name: "Since" }).click()]],
  ["desktop-since-dialog", { width: 1280, height: 900 }, state(), [
    (p) => p.getByRole("button", { name: "Since" }).click(),
    (p) => p.getByRole("button", { name: "Edit trackers" }).click()]],
  ["desktop-since-armed", { width: 1280, height: 900 }, state(), [
    (p) => p.getByRole("button", { name: "Since" }).click(),
    (p) => p.getByRole("button", { name: "Reset", exact: true }).nth(1).click()]],
  ["desktop-habit-analytics", { width: 1280, height: 900 }, state({ dark: true }), [
    (p) => p.getByRole("button", { name: "Habits", exact: true }).nth(1).click()]],
  ["desktop-banner", { width: 1280, height: 900 }, state(), [(p) => p.getByRole("button", { name: "Skip" }).click()]],
  ["desktop-zoom", { width: 1280, height: 900 }, state(), [(p) => p.locator('[data-node-id="m1"]').dblclick()]],
  ["desktop-delete", { width: 1280, height: 900 }, state(), [
    (p) => p.locator('[data-node-id="t2"] >> text=⋯').click(),
    (p) => p.getByRole("button", { name: "Delete" }).click()]],
  ["desktop-deadline-dialog", { width: 1280, height: 900 }, state(), [
    (p) => p.locator('[data-node-id="t2"] >> text=⋯').click(),
    (p) => p.getByRole("button", { name: "Edit deadline" }).click()]],
  ["desktop-add-child", { width: 1280, height: 900 }, state(), [
    (p) => p.locator('[data-node-id="m2"]').getByTitle("Add something under this").click()]],
  ["phone-focus", { width: 390, height: 844 }, state(), []],
  ["phone-budget", { width: 390, height: 844 }, state(), [(p) => p.getByRole("button", { name: "Budget", exact: true }).click()]],
  ["phone-goals", { width: 390, height: 844 }, state(), [(p) => p.getByRole("button", { name: "Goals" }).click()]],
  ["phone-track", { width: 390, height: 844 }, state(), [(p) => p.getByRole("button", { name: "Track" }).click()]],
  ["phone-activity", { width: 390, height: 844 }, state({ dark: true }), [(p) => p.getByRole("button", { name: "Activity" }).click()]],
  ["phone-menu", { width: 390, height: 844 }, state(), [(p) => p.getByRole("button", { name: "Menu" }).click()]],
];

const browser = await chromium.launch();
for (const [name, viewport, saved, steps] of scenarios) {
  // No service worker: its offline-cache downloads only add network noise here.
  const ctx = await browser.newContext({ viewport, deviceScaleFactor: 1, reducedMotion: "reduce", serviceWorkers: "block" });
  const page = await ctx.newPage();
  await page.clock.setFixedTime(new Date(`${day}T10:00:00Z`));
  await page.addInitScript((s) => {
    localStorage.setItem("altitude-app-v2", JSON.stringify(s));
    let seed = 42;   // fixed Math.random: same quote, same ids
    Math.random = () => ((seed = (seed * 16807) % 2147483647) - 1) / 2147483646;
  }, saved);
  await page.goto(base, { waitUntil: "load" });
  await page.getByText("ALTITUDE").first().waitFor();
  for (const step of steps) await step(page);
  // Load every face the app uses before the shot, not only the ones on screen.
  await page.evaluate(() => Promise.all([
    "400 16px Inter", "500 16px Inter", "600 16px Inter", "700 16px Inter",
    "600 16px Archivo", "700 16px Archivo", "800 16px Archivo",
  ].map((f) => document.fonts.load(f))));
  await page.waitForFunction(() => document.fonts.status === "loaded");
  // Back to the top: a full-page shot draws the sticky header at the scroll position.
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.waitForTimeout(300);
  // Toasts are hidden: they are fixed to the window (so they move with the
  // scroll position) and close themselves after 10 s.
  await page.screenshot({ path: `${outDir}/${name}.png`, fullPage: true, animations: "disabled", caret: "hide",
    style: '[role="status"] { visibility: hidden !important; }' });
  await ctx.close();
  console.log(`shot ${name}`);
}
await browser.close();
