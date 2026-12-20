import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import Root from "./Root.jsx";
import { setViewport } from "./test/setup.js";

/* The whole app in local-only mode (no VITE_API_URL in tests), driven the way
   a user drives it. These tests pin the behaviour that the restructure must
   keep. */

const KEY = "altitude-app-v2";

async function renderApp(saved) {
  if (saved) localStorage.setItem(KEY, JSON.stringify(saved));
  const user = userEvent.setup();
  render(<Root />);
  await screen.findByText("ALTITUDE");
  return user;
}

// Stats, the distraction log, timer settings, dark mode and sync live in the header menu.
async function fromMenu(user, name) {
  await user.click(screen.getByRole("button", { name: "Menu" }));
  await user.click(screen.getByRole("button", { name }));
}

const rowOf = (title) => screen.getByText(title).closest("[data-node-id]");
const saved = () => JSON.parse(localStorage.getItem(KEY) || "null");

describe("app shell", () => {
  it("starts in local-only mode with a seed plan", async () => {
    const user = await renderApp();
    await user.click(screen.getByRole("button", { name: "Menu" }));
    expect(screen.getByText("Local only")).toBeInTheDocument();
    expect(screen.getByText("2026")).toBeInTheDocument();
    expect(screen.queryByText("Sign in to sync")).not.toBeInTheDocument();
  });

  it("loads the saved workspace", async () => {
    await renderApp({ nodes: [{ id: "a", parentId: null, title: "Saved plan", done: false }] });
    expect(screen.getByText("Saved plan")).toBeInTheDocument();
    expect(screen.queryByText("2026")).not.toBeInTheDocument();
  });

  it("switches between light and dark and remembers it", async () => {
    const user = await renderApp();
    await fromMenu(user, "Dark");
    await user.click(screen.getByRole("button", { name: "Menu" }));
    expect(screen.getByRole("button", { name: "Light" })).toBeInTheDocument();
    expect(document.body.style.background).toBe("rgb(16, 24, 32)");
    await waitFor(() => expect(saved()?.dark).toBe(true));
  });
});

describe("plan tree", () => {
  it("adds an item and saves it", async () => {
    const user = await renderApp();
    await user.type(screen.getByPlaceholderText("New item — type and press Enter"), "Write tests{Enter}");
    expect(screen.getByText("Write tests")).toBeInTheDocument();
    await waitFor(() => expect(saved()?.nodes.map((n) => n.title)).toContain("Write tests"));
  });

  it("checks an item, then undo and redo", async () => {
    const user = await renderApp({ nodes: [{ id: "a", parentId: null, title: "Task A", done: false }] });
    await user.click(within(rowOf("Task A")).getByRole("button", { name: "Mark done" }));
    expect(within(rowOf("Task A")).getByRole("button", { name: "Mark not done" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Undo check/ }));
    expect(within(rowOf("Task A")).getByRole("button", { name: "Mark done" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Redo" }));
    expect(within(rowOf("Task A")).getByRole("button", { name: "Mark not done" })).toBeInTheDocument();
  });

  it("checking the last open child checks the parent", async () => {
    const user = await renderApp({ nodes: [
      { id: "p", parentId: null, title: "Parent", done: false, expanded: true },
      { id: "a", parentId: "p", title: "Child A", done: true },
      { id: "b", parentId: "p", title: "Child B", done: false },
    ] });
    await user.click(within(rowOf("Child B")).getByRole("button", { name: "Mark done" }));
    expect(within(rowOf("Parent")).getByRole("button", { name: "Mark not done" })).toBeInTheDocument();
  });

  it("deletes an item after confirmation", async () => {
    const user = await renderApp({ nodes: [{ id: "a", parentId: null, title: "Doomed", done: false }] });
    await user.click(screen.getByRole("button", { name: "More actions for Doomed" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    const dialog = screen.getByRole("dialog", { name: "Delete this item?" });
    await user.click(within(dialog).getByRole("button", { name: "Delete" }));
    expect(screen.queryByText("Doomed")).not.toBeInTheDocument();
  });

  it("drags a row into another row", async () => {
    await renderApp({ nodes: [
      { id: "a", parentId: null, title: "Alpha", done: false },
      { id: "b", parentId: null, title: "Beta", done: false },
    ] });
    // jsdom has no layout: say the pointer is over the middle of Alpha's row.
    const target = rowOf("Alpha");
    const before = document.elementFromPoint;
    document.elementFromPoint = () => target;
    target.getBoundingClientRect = () => ({ top: 0, height: 40, left: 0, width: 300, bottom: 40, right: 300 });
    try {
      const grip = within(rowOf("Beta")).getByRole("button", { name: "Drag to reorder" });
      act(() => { grip.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true, button: 0 })); });
      act(() => { window.dispatchEvent(new MouseEvent("pointermove", { clientX: 10, clientY: 20 })); });
      act(() => { window.dispatchEvent(new MouseEvent("pointerup")); });
    } finally {
      document.elementFromPoint = before;
    }
    expect(screen.getByRole("button", { name: /Undo move/ })).toBeInTheDocument();
    await waitFor(() => expect(saved()?.nodes.find((n) => n.id === "b").parentId).toBe("a"));
  });

  it("zooms into an item and back out with Escape", async () => {
    const user = await renderApp({ nodes: [
      { id: "p", parentId: null, title: "Parent", done: false },
      { id: "c", parentId: "p", title: "Inner", done: false },
      { id: "o", parentId: null, title: "Other", done: false },
    ] });
    fireEvent.doubleClick(rowOf("Parent"));
    expect(screen.getByText("Inner")).toBeInTheDocument();
    expect(screen.queryByText("Other")).not.toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.getByText("Other")).toBeInTheDocument();
  });
});

describe("timer", () => {
  it("starts and pauses with the button and with Space", async () => {
    const user = await renderApp();
    expect(screen.getByRole("img", { name: "25:00 remaining" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Start" }));
    expect(screen.getByRole("button", { name: "Pause" })).toBeInTheDocument();
    await user.keyboard(" ");
    expect(screen.getByRole("button", { name: "Start" })).toBeInTheDocument();
  });

  it("Space presses a focused button and does nothing in a dialog", async () => {
    const user = await renderApp();
    await user.click(screen.getByRole("button", { name: "Menu" }));
    await user.click(screen.getByRole("button", { name: "Stats" }));
    expect(screen.getByRole("dialog", { name: "Focus stats" })).toHaveFocus();
    await user.keyboard(" ");
    expect(screen.getByRole("button", { name: "Start" })).toBeInTheDocument();
  });

  it("skip moves to a short break", async () => {
    const user = await renderApp();
    await user.click(screen.getByRole("button", { name: "Skip" }));
    expect(screen.getByRole("img", { name: "05:00 remaining" })).toBeInTheDocument();
    expect(screen.getByText(/Break earned/)).toBeInTheDocument();
  });

  it("a finished focus session is logged", async () => {
    const user = await renderApp({ settings: { work: 1 } });
    expect(screen.getByRole("img", { name: "01:00 remaining" })).toBeInTheDocument();
    const t0 = Date.now();
    const realNow = Date.now;
    await user.click(screen.getByRole("button", { name: "Start" }));
    try {
      Date.now = () => t0 + 61_000;     // jump past the end of the session
      await waitFor(() => expect(screen.getByText(/Break earned/)).toBeInTheDocument());
    } finally {
      Date.now = realNow;
    }
    expect(screen.getByText(/Today:/).textContent).toMatch(/1\s*pomodoro\b/);
    await waitFor(() => expect(saved()?.sessions).toHaveLength(1));
  });

  it("timer settings change the session length", async () => {
    const user = await renderApp();
    await fromMenu(user, "Timer settings");
    const input = screen.getByLabelText("Focus length (min)");
    await user.clear(input);
    await user.type(input, "10");
    expect(screen.getByRole("img", { name: "10:00 remaining" })).toBeInTheDocument();
  });

  it("an empty or too large length is corrected when the field loses focus", async () => {
    const user = await renderApp();
    await fromMenu(user, "Timer settings");
    const input = screen.getByLabelText("Focus length (min)");
    await user.clear(input);
    expect(input).toHaveValue(null);          // empty while the user types
    await user.tab();
    expect(input).toHaveValue(25);            // back to the last valid value
    await user.clear(input);
    await user.type(input, "999");
    await user.tab();
    expect(input).toHaveValue(180);
    expect(screen.getByRole("img", { name: "180:00 remaining" })).toBeInTheDocument();
  });
});

describe("distractions", () => {
  it("parks a distraction and lists it in the log", async () => {
    const user = await renderApp();
    await user.type(screen.getByPlaceholderText("Type it, drop it, back to work"), "Check email{Enter}");
    await fromMenu(user, "Distraction log (1)");
    expect(screen.getByText("Check email")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "done" }));
    expect(screen.queryByText("Check email")).not.toBeInTheDocument();
  });

  it("D focuses the distraction field and N the new-item field", async () => {
    const user = await renderApp();
    await user.keyboard("d");
    expect(screen.getByPlaceholderText("Type it, drop it, back to work")).toHaveFocus();
    act(() => document.activeElement.blur());
    await user.keyboard("n");
    expect(screen.getByPlaceholderText("New item — type and press Enter")).toHaveFocus();
  });
});

describe("phone layout", () => {
  it("shows tabs and only the chosen panel", async () => {
    setViewport(390);
    const user = await renderApp();
    const tabs = screen.getAllByRole("button", { name: "Budget" });
    expect(tabs.length).toBeGreaterThan(0);
    expect(screen.getByText("ACTIVE TASK")).toBeVisible();
    await user.click(tabs[0]);
    expect(screen.getByText("ACTIVE TASK")).not.toBeVisible();
  });

  it("keeps the header actions in the menu", async () => {
    setViewport(390);
    const user = await renderApp();
    expect(screen.queryByRole("button", { name: "Stats" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Menu" }));
    expect(screen.getByRole("button", { name: "Stats" })).toBeInTheDocument();
  });
});

describe("habits and trackers", () => {
  it("ticks a habit, counts the habit streak, and undo clears it", async () => {
    const user = await renderApp();
    await user.click(screen.getByRole("button", { name: "Mark Read done" }));
    expect(screen.getByRole("button", { name: "Mark Read not done" })).toBeInTheDocument();
    await waitFor(() => expect(Object.values(saved()?.habitLog || {})[0]).toEqual({ "hb-read": true }));

    const activity = screen.getByRole("region", { name: "Activity" });
    await user.click(within(activity).getByRole("button", { name: "Habits" }));
    expect(within(activity).getByRole("button", { name: "Habits" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByText(/1d habit streak/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Undo habit/ }));
    expect(screen.getByRole("button", { name: "Mark Read done" })).toBeInTheDocument();
  });

  it("a Since counter resets in two steps", async () => {
    const user = await renderApp({
      sinceItems: [{ id: "s1", name: "No sugar", icon: "🍬", order: 0, active: true, kind: "reset", createdAt: "2020-01-01" }],
    });
    const panel = () => screen.getByRole("region", { name: "Track" });
    await user.click(within(panel()).getByRole("button", { name: "Since" }));
    await user.click(within(panel()).getByRole("button", { name: "Reset" }));
    await user.click(within(panel()).getByRole("button", { name: "Cancel" }));
    expect(saved()?.sinceLog ?? {}).toEqual({});
    await user.click(within(panel()).getByRole("button", { name: "Reset" }));
    await user.click(within(panel()).getByRole("button", { name: "Reset to 0" }));
    await waitFor(() => expect(saved()?.sinceLog?.s1).toHaveLength(1));
  });
});

describe("dialogs", () => {
  it("the habit editor opens prayer settings in its place", async () => {
    const user = await renderApp();
    await user.click(screen.getByRole("button", { name: "Edit habits" }));
    expect(screen.getByText("Demo data")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Prayer times · set location/ }));
    expect(screen.queryByText("Demo data")).not.toBeInTheDocument();
    expect(screen.getAllByText("Prayer times").length).toBeGreaterThan(1); // header button + dialog title
  });

  it("Deadlines lists open items and 'done' checks one", async () => {
    const user = await renderApp({ nodes: [
      { id: "a", parentId: null, title: "File taxes", done: false, deadline: "2020-01-01T09:00:00Z" },
    ] });
    await user.click(screen.getByRole("button", { name: /Deadlines · 1 overdue/ }));
    await user.click(screen.getByRole("button", { name: "done" }));
    expect(screen.getByText("Nothing scheduled. Open a row's ⋯ menu → “Set deadline”.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Deadlines" })).toBeInTheDocument();
  });
});

describe("accessibility", () => {
  it("each panel has a name, so same-named buttons can be told apart", async () => {
    await renderApp();
    for (const name of ["Timer", "Plan", "Track", "Activity", "Budget"])
      expect(screen.getByRole("region", { name })).toBeInTheDocument();
    const phase = screen.getByRole("group", { name: "Timer phase" });
    expect(within(phase).getByRole("button", { name: "Focus" })).toHaveAttribute("aria-pressed", "true");
  });

  it("a dialog has a name, closes with Escape and gives focus back", async () => {
    const user = await renderApp({ nodes: [
      { id: "p", parentId: null, title: "Parent", done: false },
      { id: "c", parentId: "p", title: "Inner", done: false },
    ] });
    fireEvent.doubleClick(rowOf("Parent"));                 // zoomed in: Escape would zoom out
    const opener = screen.getByRole("button", { name: "Menu" });  // the menu item closes with the menu
    await fromMenu(user, "Stats");
    const dialog = screen.getByRole("dialog", { name: "Focus stats" });
    expect(dialog).toHaveAttribute("aria-modal", "true");
    expect(dialog).toHaveFocus();
    expect(within(dialog).getByRole("button", { name: "Close" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(opener).toHaveFocus();
    expect(screen.getByText("Inner")).toBeInTheDocument();    // still zoomed in
  });

  it("the header shows the status buttons and keeps the rest in a menu", async () => {
    const user = await renderApp();
    expect(screen.getByRole("button", { name: /^Deadlines/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Prayer times/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Stats" })).not.toBeInTheDocument();
    const menu = screen.getByRole("button", { name: "Menu" });
    await user.click(menu);
    expect(menu).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("button", { name: "Stats" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("button", { name: "Stats" })).not.toBeInTheDocument();
    expect(menu).toHaveFocus();
  });

  it("Tab stays inside an open dialog", async () => {
    const user = await renderApp();
    await fromMenu(user, "Timer settings");
    const dialog = screen.getByRole("dialog", { name: "Timer settings" });
    for (let i = 0; i < 8; i++) {
      await user.tab();
      expect(dialog.contains(document.activeElement)).toBe(true);
    }
  });

  it("phone tabs mark the current one", async () => {
    setViewport(390);
    const user = await renderApp();
    const nav = screen.getByRole("navigation", { name: "Sections" });
    await user.click(within(nav).getByRole("button", { name: "Budget" }));
    expect(within(nav).getByRole("button", { name: "Budget" })).toHaveAttribute("aria-current", "page");
  });
});
