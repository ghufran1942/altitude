import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import indexHtml from "../../../index.html?raw";
import viteConfig from "../../../vite.config.js?raw";
import * as store from "../../lib/budget/budgetStore.js";
import { getSyncStatus, runSync } from "../../lib/budget/syncStore.js";
import { themeFor } from "../../theme/tokens.js";
import { BudgetView } from "./BudgetView.jsx";

vi.mock("../../lib/budget/budgetStore.js", () => ({
  listAccounts: vi.fn(),
  listEnvelopes: vi.fn(),
  listCategoryGroups: vi.fn(),
  listAllocations: vi.fn(),
  listMonth: vi.fn(),
  monthlyTotals: vi.fn(),
  accountTotals: vi.fn(),
  getPaycheck: vi.fn(),
  listStarting: vi.fn(),
  existingHashes: vi.fn(),
  createTransaction: vi.fn(),
  updateTransaction: vi.fn(),
}));

vi.mock("../../lib/budget/syncStore.js", () => ({ getSyncStatus: vi.fn(), runSync: vi.fn() }));

const group = (id, name, sort_order, more) =>
  ({ id, name, sort_order, archived: false, created_at: "2026-01-01T00:00:00Z", ...more });
const envelope = (id, name, more) =>
  ({ id, name, icon: "*", kind: "spending", limit_cents: null, archived: false, ...more });
const spend = (id, envelope_id, cents) => ({
  id, envelope_id, amount_cents: -cents, account_id: "a1", date: "2026-01-02",
  payee: `payee ${id}`, kind: "normal",
});

/** The view of a signed-in user, with one account and the given month. An Error as `groups` or `allocations` fails that read; a function gets the month. */
function renderView({ groups = [], envelopes = [], transactions = [], allocations = [], totals = [], userId = "u1", accounts }) {
  store.listAccounts.mockResolvedValue(accounts ?? [{ id: "a1", name: "Checking", kind: "checking", archived: false }]);
  store.listEnvelopes.mockResolvedValue(envelopes);
  if (groups instanceof Error) store.listCategoryGroups.mockRejectedValue(groups);
  else store.listCategoryGroups.mockResolvedValue(groups);
  store.listMonth.mockResolvedValue(transactions);
  if (allocations instanceof Error) store.listAllocations.mockRejectedValue(allocations);
  else if (typeof allocations === "function") store.listAllocations.mockImplementation(async (_u, m) => allocations(m));
  else store.listAllocations.mockResolvedValue(allocations);
  store.monthlyTotals.mockResolvedValue(totals);
  const onToast = vi.fn();
  render(<BudgetView C={themeFor(false)} font="sans-serif" display="sans-serif" userId={userId} onToast={onToast} />);
  return onToast;
}

beforeEach(() => {
  vi.resetAllMocks();
  for (const read of [store.monthlyTotals, store.accountTotals, store.listStarting]) read.mockResolvedValue([]);
  store.getPaycheck.mockResolvedValue(null);
  store.existingHashes.mockResolvedValue(new Set());
  getSyncStatus.mockResolvedValue(null);
});

const headings = async () => (await screen.findAllByRole("heading")).map((h) => h.textContent);
/** The text that an element holds itself, which leaves out the icon span of a row. */
const ownText = (el) =>
  [...el.childNodes].filter((n) => n.nodeType === Node.TEXT_NODE).map((n) => n.textContent).join("");
/** The group headings and envelope names on screen, in document order. */
const outline = (names) => screen.getAllByText((text) => names.includes(text)).map(ownText);

describe("BudgetView: By envelope list", () => {
  // R-140, R-128, D-29: group order is not server order; inside a group, spent descending.
  it("puts each row under its group heading in display order, with Other last", async () => {
    renderView({
      groups: [
        group("g1", "Everyday", 1),
        group("g2", "Bills", 0),
        group("g3", "Unused", 2),
        group("g4", "Retired", 3, { archived: true }),
      ],
      envelopes: [
        envelope("e1", "Groceries", { group_id: "g1" }),
        envelope("e2", "Dining", { group_id: "g1" }),
        envelope("e3", "Rent", { group_id: "g2" }),
        envelope("e4", "Fun", { group_id: null }),
        envelope("e5", "Gifts", { group_id: "gx" }),
        envelope("e6", "Misc"), // a local row without the key group_id
        envelope("e7", "Cable", { group_id: "g4" }),
      ],
      transactions: [
        spend("t1", "e1", 1000), spend("t2", "e2", 3000), spend("t3", "e3", 200),
        spend("t4", "e4", 500), spend("t5", "e5", 900), spend("t6", "e6", 100),
        spend("t7", "e7", 400), spend("t8", null, 700),
      ],
    });

    expect(await headings()).toEqual(["Bills", "Everyday", "Retired", "Other"]);
    const expected = [
      "Bills", "Rent",
      "Everyday", "Dining", "Groceries",
      "Retired", "Cable",
      "Other", "Gifts", "Unassigned", "Fun", "Misc",
    ];
    expect(outline([...expected, "Unused"])).toEqual(expected);
  });

  // R-140: with no groups, every row has no group.
  it("shows every row under Other when there are no category groups", async () => {
    renderView({
      envelopes: [envelope("e1", "Groceries", { group_id: null }), envelope("e2", "Rent", { group_id: null })],
      transactions: [spend("t1", "e1", 100), spend("t2", "e2", 200)],
    });

    expect(await headings()).toEqual(["Other"]);
    expect(outline(["Other", "Groceries", "Rent"])).toEqual(["Other", "Rent", "Groceries"]);
  });

  // R-140, D-29: a heading shows only when it has rows.
  it("shows no Other heading when every row has a group", async () => {
    renderView({
      groups: [group("g1", "Bills", 0)],
      envelopes: [envelope("e1", "Rent", { group_id: "g1" })],
      transactions: [spend("t1", "e1", 100)],
    });

    expect(await headings()).toEqual(["Bills"]);
    expect(screen.queryByText("Other")).not.toBeInTheDocument();
  });

  // R-140, Defaults "Error behaviour": a failed read is reported as the other budget reads are.
  it("shows the error text when the category groups cannot be loaded", async () => {
    renderView({
      groups: new Error("load category groups: boom"),
      envelopes: [envelope("e1", "Rent", { group_id: null })],
    });

    expect(await screen.findByText("load category groups: boom")).toBeInTheDocument();
  });
});

const allocation = (envelope_id, amount_cents, month = "2026-12") => ({ envelope_id, month, amount_cents });
/** A monthly total as the server gives it: spending is negative. */
const total = (envelope_id, month, cents) => ({ envelope_id, month, total_cents: -cents });
/** The "By envelope" row of an envelope: the parent of its name cell. */
const rowOf = async (name) => (await screen.findByText(name)).parentElement;
const barWidth = (row) => [...row.querySelectorAll("div")].find((d) => d.style.width.endsWith("%")).style.width;
const reference = (row) => within(row).queryByText(/^(limit|assigned|avg) /)?.textContent ?? null;

describe("BudgetView: envelope bar reference", () => {
  // Only Date is faked, so findBy keeps its real timers.
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date("2026-12-15T12:00:00Z"));
  });
  afterEach(() => vi.useRealTimers());

  // R-142, D-21: the limit, else the month allocation, else the average of the earlier months.
  it("measures each bar against the limit, else the allocation, else the average", async () => {
    renderView({
      envelopes: [
        envelope("e1", "Groceries"),
        envelope("e2", "Rent", { limit_cents: 20000 }),
        envelope("e3", "Dining"),
        envelope("e4", "Fun"),
      ],
      transactions: [
        spend("t1", "e1", 5000), spend("t2", "e2", 5000), spend("t3", "e3", 5000),
        spend("t4", "e4", 5000), spend("t5", null, 700),
      ],
      allocations: [allocation("e1", 25000), allocation("e2", 25000)],
      totals: [total("e1", "2026-11", 10000), total("e3", "2026-11", 10000)],
    });

    const expected = [
      ["Groceries", "assigned $250.00", "20%"],
      ["Rent", "limit $200.00", "25%"],
      ["Dining", "avg $100.00", "50%"],
      ["Fun", null, "0%"],
      ["Unassigned", null, "0%"],
    ];
    const shown = [];
    for (const [name] of expected) {
      const row = await rowOf(name);
      shown.push([name, reference(row), barWidth(row)]);
    }
    expect(shown).toEqual(expected);
  });

  // R-142, D-21: spending above the allocation fills the bar and is marked as it is for the other references.
  it("fills the bar and shows the excess when spending is above the allocation", async () => {
    renderView({
      envelopes: [envelope("e1", "Groceries")],
      transactions: [spend("t1", "e1", 30000)],
      allocations: [allocation("e1", 25000)],
    });

    const row = await rowOf("Groceries");
    expect(reference(row)).toBe("assigned $250.00");
    expect(barWidth(row)).toBe("100%");
    expect(within(row).getByText("over $50.00")).toBeInTheDocument();
  });

  // R-142, R-129: an allocation of 0 is an amount, so the average does not replace it.
  it("shows an allocation of 0 as assigned, not the average", async () => {
    renderView({
      envelopes: [envelope("e1", "Groceries")],
      transactions: [spend("t1", "e1", 5000)],
      allocations: [allocation("e1", 0)],
      totals: [total("e1", "2026-11", 10000)],
    });

    expect(reference(await rowOf("Groceries"))).toBe("assigned $0.00");
  });

  // R-142: the allocation is that of the month on show.
  it("uses the allocation of the month on show after a month change", async () => {
    const byMonth = { "2026-12": [allocation("e1", 25000)], "2026-11": [allocation("e1", 40000, "2026-11")] };
    renderView({
      envelopes: [envelope("e1", "Groceries")],
      transactions: [spend("t1", "e1", 10000)],
      totals: [total("e1", "2026-09", 20000)],
      allocations: (month) => byMonth[month] ?? [],
    });

    expect(await screen.findByText("assigned $250.00")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Previous month" }));
    expect(await screen.findByText("assigned $400.00")).toBeInTheDocument();
    expect(barWidth(await rowOf("Groceries"))).toBe("25%");
    fireEvent.click(screen.getByRole("button", { name: "Previous month" }));
    expect(await screen.findByText("avg $200.00")).toBeInTheDocument();
    expect(screen.queryByText(/^assigned /)).not.toBeInTheDocument();
  });

  // R-142, Defaults "Error text": a failed read is reported as the other budget reads are.
  it("shows the error text when the allocations cannot be loaded", async () => {
    renderView({
      envelopes: [envelope("e1", "Rent")],
      allocations: new Error("load allocations: boom"),
    });

    expect(await screen.findByText("load allocations: boom")).toBeInTheDocument();
  });
});

const part = (id, envelope_id, cents, transfer_account_id = null) =>
  ({ id, envelope_id, amount_cents: cents, transfer_account_id });
/** A split row; its own envelope_id must not be read. */
const split = (id, envelope_id, splits) => ({
  ...spend(id, envelope_id, -splits.reduce((sum, p) => sum + p.amount_cents, 0)), splits,
});

describe("BudgetView: split rows in the month view", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date("2026-12-15T12:00:00Z"));
  });
  afterEach(() => vi.useRealTimers());

  const envelopes = [
    envelope("e1", "Groceries", { limit_cents: 5000 }),
    envelope("e2", "Dining", { limit_cents: 1000 }),
    envelope("e3", "Rent", { limit_cents: 100 }),
  ];
  const payees = () => screen.queryAllByText(/^payee /).map((el) => el.textContent);
  const listCount = () => screen.getByText(/^(Transactions|Filtered) · \d+$/).textContent;
  const cardValue = (label) => screen.getByText(label).nextSibling.textContent;
  const spentOf = async (name) => (await rowOf(name)).lastElementChild.textContent;

  // R-144, D-68, A121: one list row per split; the filter reads the parts.
  it("lists a split row once and filters it by its parts", async () => {
    renderView({
      envelopes,
      transactions: [
        split("t1", "e3", [part("s1", "e1", -700), part("s2", "e2", -300)]),
        split("t2", null, [part("s3", "e1", -200), part("s4", null, -100)]),
        split("t3", "e2", [part("s5", "e1", -400), part("s6", null, -100, "a2")]),
        spend("t4", "e3", 50),
      ],
    });

    expect(await screen.findAllByText("split · 2 parts")).toHaveLength(3);
    expect(payees()).toEqual(["payee t1", "payee t2", "payee t3", "payee t4"]);
    expect(listCount()).toBe("Transactions · 4");
    const cases = [
      ["Groceries", ["payee t1", "payee t2", "payee t3"]],
      ["Dining", ["payee t1"]],
      ["Rent", ["payee t4"]],
      ["Unassigned", ["payee t2", "payee t3"]],
    ];
    for (const [name, expected] of cases) {
      fireEvent.click(await rowOf(name));
      expect([name, payees(), listCount()]).toEqual([name, expected, `Filtered · ${expected.length}`]);
      fireEvent.click(screen.getByRole("button", { name: "Clear filter" }));
    }
  });

  // R-145, R-126, D-14: each part counts, transfer parts do not, and the row envelope is not read.
  it.each([null, "e3"])("counts the parts of a split row with row envelope %s", async (rowEnvelope) => {
    renderView({
      envelopes,
      transactions: [split("t1", rowEnvelope, [part("s1", "e1", -7000), part("s2", null, -3000, "a2")])],
    });

    expect(await spentOf("Groceries")).toBe("$70.00");
    expect(await spentOf("Rent")).toBe("$0.00");
    expect(cardValue("Spent")).toBe("$70.00");
    expect(screen.queryByText("Unassigned")).not.toBeInTheDocument();
  });

  // R-145, A88: parts without envelope and above 0 are income; a split transaction counts once.
  it("takes income from the parts and counts each split transaction once", async () => {
    renderView({
      envelopes,
      transactions: [
        split("t1", "e1", [part("s1", null, 2000), part("s2", null, 3000)]),
        { ...spend("t2", "e1", 100), splits: [] },
        spend("t3", "e2", 200),
      ],
    });

    expect(await spentOf("Groceries")).toBe("$1.00");
    expect(cardValue("Income")).toBe("$50.00");
    expect(cardValue("Spent")).toBe("$3.00");
    expect(cardValue("Transactions")).toBe("3");
    expect(listCount()).toBe("Transactions · 3");
  });

  const over = (name, limit, spent) => `${name} is over its ${limit} limit — ${spent} spent in December 2026.`;
  const groceries = over("Groceries", "$50.00", "$70.00");
  const dining = over("Dining", "$10.00", "$30.00");
  const toasts = [
    ["two parts, in part order", [part("s1", "e1", -7000), part("s2", "e2", -3000)], [groceries, dining]],
    ["two parts, reversed", [part("s2", "e2", -3000), part("s1", "e1", -7000)], [dining, groceries]],
    ["two parts with one envelope", [part("s1", "e1", -4000), part("s2", "e1", -3000)], [groceries]],
    // Groceries is over through t8, but its only part here is a transfer.
    ["a transfer part", [part("s1", "e1", -3000, "a2"), part("s2", "e2", -3000)], [dining], [spend("t8", "e1", 6000)]],
  ];
  // Rent, the row envelope that the form sends, is over its limit through this row.
  const rent = spend("t9", "e3", 500);

  // R-217, D-68, A121: the parts of the row that the store returns decide; the onSave value has no splits.
  it.each(toasts)("warns after a new split is saved: %s", async (_case, parts, expected, others = []) => {
    const saved = split("t1", "e3", parts);
    const onToast = renderView({ envelopes, transactions: [rent, ...others] });
    store.createTransaction.mockImplementation(async () => {
      store.listMonth.mockResolvedValue([saved, rent, ...others]);
      return saved;
    });

    fireEvent.click(await screen.findByRole("button", { name: "Add" }));
    fireEvent.change(screen.getByPlaceholderText("0.00"), { target: { value: "100" } });
    fireEvent.change(screen.getByDisplayValue("Unassigned"), { target: { value: "e3" } });
    fireEvent.click(screen.getByRole("button", { name: "Add transaction" }));

    await waitFor(() => expect(onToast).toHaveBeenCalled());
    expect(onToast.mock.calls.map(([text]) => text)).toEqual(expected);
  });

  // R-217, R-146: an edit warns from the returned row; a row without parts gives one toast as before.
  it.each([
    ["a split row", split("t1", "e3", [part("s1", "e1", -7000), part("s2", "e2", -3000)]), [groceries, dining]],
    ["a row without parts", spend("t1", "e1", 7000), [groceries]],
  ])("warns after an edit of %s is saved", async (_case, saved, expected) => {
    const onToast = renderView({ envelopes, transactions: [saved, rent] });
    store.updateTransaction.mockResolvedValue(saved);

    fireEvent.click(await screen.findByText("payee t1"));
    fireEvent.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() => expect(onToast).toHaveBeenCalled());
    expect(onToast.mock.calls.map(([text]) => text)).toEqual(expected);
  });
});

const synced = { plan_id: "p1", plan_name: "Home", first_sync_done: true, interval_minutes: 30, last_run: null };
const unsynced = { ...synced, plan_id: null, plan_name: null, first_sync_done: false };
/** A sync control of the view: the header button, or the offer on the setup screen. */
const syncButton = () => screen.queryByRole("button", { name: /sync/i });
const click = (name) => fireEvent.click(screen.getByRole("button", { name }));
const setupScreen = () => screen.findByRole("button", { name: "Set up my budget" });

describe("BudgetView: YNAB sync", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date("2026-12-15T12:00:00Z"));
    localStorage.clear();
  });
  afterEach(() => vi.useRealTimers());

  // R-139, D-23: the header button opens the sync panel.
  it("shows the Sync button in cloud mode with a status, and it opens the panel", async () => {
    getSyncStatus.mockResolvedValue(synced);
    renderView({});

    fireEvent.click(await screen.findByRole("button", { name: "Sync" }));
    expect(await screen.findByRole("button", { name: "Sync now" })).toBeInTheDocument();
  });

  // R-139: the setup screen has no header, so it has its own offer.
  it("offers the sync on the setup screen in cloud mode with a status", async () => {
    getSyncStatus.mockResolvedValue(unsynced);
    renderView({ accounts: [] });

    await setupScreen();
    fireEvent.click(await screen.findByRole("button", { name: /sync/i }));
    expect(await screen.findByRole("button", { name: "Replace and sync" })).toBeInTheDocument();
  });

  // R-139, D-23, Defaults "Error text": no status, no control; a failed read is a toast.
  const noStatus = [
    ["null", () => getSyncStatus.mockResolvedValue(null), []],
    ["a failed read", () => getSyncStatus.mockRejectedValue(new Error("status: boom")), [["status: boom"]]],
  ];
  it.each(noStatus.flatMap((row) => [["budget", ...row], ["setup screen", ...row]]))(
    "shows no sync control on the %s when the status is %s", async (screenName, _case, arrange, toasts) => {
      arrange();
      const onToast = renderView(screenName === "setup screen" ? { accounts: [] } : {});

      if (screenName === "setup screen") await setupScreen();
      else await screen.findByText("By envelope");
      await waitFor(() => expect(getSyncStatus).toHaveBeenCalled());
      await act(async () => {});
      expect(syncButton()).not.toBeInTheDocument();
      expect(onToast.mock.calls).toEqual(toasts);
    });

  // R-139: local mode neither shows a control nor reads the status.
  it("shows no sync control and reads no status in local mode", async () => {
    getSyncStatus.mockResolvedValue(synced);
    renderView({ userId: null });

    fireEvent.click(await setupScreen());
    await screen.findByText("By envelope");
    expect(syncButton()).not.toBeInTheDocument();
    expect(getSyncStatus).not.toHaveBeenCalled();
  });

  /* A budget with one December row, filtered to its envelope, and the panel open
     with a run that stays pending until the test ends it. */
  async function startFilteredRun() {
    let resolve, reject;
    runSync.mockReturnValue(new Promise((res, rej) => { resolve = res; reject = rej; }));
    getSyncStatus.mockResolvedValue(synced);
    const onToast = renderView({
      envelopes: [envelope("e1", "Groceries")],
      transactions: [spend("t1", "e1", 100), spend("t2", null, 200)],
    });
    fireEvent.click(await rowOf("Groceries"));
    expect(screen.getByText("Filtered · 1")).toBeInTheDocument();
    fireEvent.click(await screen.findByRole("button", { name: "Sync" }));
    fireEvent.click(await screen.findByRole("button", { name: "Sync now" }));
    expect(runSync).toHaveBeenCalledWith({ replace: false });
    const reads = [store.listAccounts, store.listEnvelopes, store.monthlyTotals,
      store.accountTotals, store.getPaycheck, store.listMonth];
    const counts = () => reads.map((read) => read.mock.calls.length);
    return { onToast, resolve, reject, counts, before: counts() };
  }

  // R-175, D-50: all budget reads run again and the filter is cleared.
  it("reloads the budget and clears the envelope filter after a run", async () => {
    const { resolve, counts, before } = await startFilteredRun();
    store.listMonth.mockResolvedValue([spend("t3", "e1", 300), spend("t4", null, 400)]);

    await act(async () => resolve({}));
    expect(await screen.findByText("payee t4")).toBeInTheDocument();
    expect(screen.getByText("payee t3")).toBeInTheDocument();
    expect(screen.getByText("Transactions · 2")).toBeInTheDocument();
    expect(counts().map((count, i) => count > before[i])).toEqual(before.map(() => true));
  });

  // R-175: only a successful run reloads.
  it("keeps the filter and loads nothing after a failed run", async () => {
    const { onToast, reject, counts, before } = await startFilteredRun();

    await act(async () => reject(new Error("YNAB request failed")));
    expect(onToast.mock.calls).toEqual([["YNAB request failed"]]);
    expect(screen.getByText("Filtered · 1")).toBeInTheDocument();
    expect(counts()).toEqual(before);
  });

  // R-175: the month on show when the run ends, not when it started.
  it("loads the month on show when the panel was closed and the month changed during the run", async () => {
    const { resolve } = await startFilteredRun();
    click("Close");
    click("Previous month");
    await screen.findByText("November 2026");
    await screen.findByText(/^(Transactions|Filtered) · /);
    store.listMonth.mockImplementation(async (_u, month) =>
      [spend(month === "2026-11" ? "november" : "december", null, 100)]);
    const calls = store.listMonth.mock.calls.length;

    await act(async () => resolve({}));
    expect(await screen.findByText("payee november")).toBeInTheDocument();
    expect(store.listMonth.mock.calls.length).toBeGreaterThan(calls);
    expect(store.listMonth.mock.lastCall).toEqual(["u1", "2026-11"]);
    expect(screen.queryByText("payee december")).not.toBeInTheDocument();
  });

  // R-220, D-50: the December reload of a run answers after November is on show.
  it.each([
    ["transactions first", ["rows", "assigned"]],
    ["allocations first", ["assigned", "rows"]],
  ])("keeps the month on show when the answers of another month arrive late, %s", async (_case, order) => {
    const { resolve } = await startFilteredRun();
    const late = {
      rows: [spend("d1", "e1", 30000), spend("d2", null, 500)],
      assigned: [allocation("e1", 25000)],
    };
    const answer = {};
    const pending = (name) => new Promise((done) => { answer[name] = () => done(late[name]); });
    const december = { rows: pending("rows"), assigned: pending("assigned") };
    store.listMonth.mockImplementation(async (_u, month) =>
      month === "2026-12" ? december.rows : [spend("n1", "e1", 10000)]);
    store.listAllocations.mockImplementation(async (_u, month) =>
      month === "2026-12" ? december.assigned : [allocation("e1", 40000, month)]);

    await act(async () => resolve({}));
    expect(store.listMonth.mock.lastCall).toEqual(["u1", "2026-12"]);
    expect(store.listAllocations.mock.lastCall).toEqual(["u1", "2026-12"]);
    click("Close");
    click("Previous month");
    expect(await screen.findByText("assigned $400.00")).toBeInTheDocument();

    const onScreen = async () => ({
      payees: screen.queryAllByText(/^payee /).map((el) => el.textContent),
      count: screen.getByText(/^Transactions · /).textContent,
      spent: screen.getByText("Spent").nextSibling.textContent,
      reference: reference(await rowOf("Groceries")),
      bar: barWidth(await rowOf("Groceries")),
    });
    const november = {
      payees: ["payee n1"], count: "Transactions · 1", spent: "$100.00",
      reference: "assigned $400.00", bar: "25%",
    };
    expect(await onScreen()).toEqual(november);
    for (const name of order) {
      await act(async () => answer[name]());
      expect(await onScreen()).toEqual(november);
    }
  });

  // R-200, D-62, E6: a reload that fails after a run is one toast, never a rejection.
  it.each([
    ["the accounts", ["listAccounts"]],
    ["the month", ["listMonth"]],
    ["the accounts and the month", ["listAccounts", "listMonth"]],
  ])("shows one toast and enables the panel again when the reload of %s fails", async (_case, failing) => {
    const unhandled = vi.fn();
    process.on("unhandledRejection", unhandled);
    try {
      const { onToast, resolve } = await startFilteredRun();
      for (const read of failing) store[read].mockRejectedValue(new Error("load budget: boom"));
      const statusReads = getSyncStatus.mock.calls.length;

      await act(async () => resolve({}));
      // Node reports an unhandled rejection only after the microtasks of this turn.
      await act(() => new Promise((done) => setImmediate(done)));
      expect(onToast.mock.calls).toEqual([["load budget: boom"]]);
      expect(unhandled).not.toHaveBeenCalled();
      expect(getSyncStatus.mock.calls.length).toBe(statusReads + 1);
      expect(screen.getByRole("button", { name: "Sync now" })).toBeEnabled();
      expect(screen.getByRole("checkbox")).toBeEnabled();
    } finally {
      process.off("unhandledRejection", unhandled);
    }
  });

  // R-175, D-6: the first sync from the setup screen brings the accounts.
  it("shows the budget when a run from the setup screen brings an account", async () => {
    getSyncStatus.mockResolvedValue(unsynced);
    renderView({ accounts: [] });
    runSync.mockImplementation(async () => {
      store.listAccounts.mockResolvedValue([{ id: "a1", name: "Imported", kind: "checking", archived: false }]);
      return {};
    });

    await setupScreen();
    fireEvent.click(await screen.findByRole("button", { name: /sync/i }));
    fireEvent.click(await screen.findByRole("checkbox"));
    click("Replace and sync");
    expect(await screen.findByText("By envelope")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Set up my budget" })).not.toBeInTheDocument();
  });
  const FAILED = "load budget: boom";
  const tryAgain = () => screen.queryByRole("button", { name: "Try again" });

  /* A budget whose first read of the month fails, so the error screen is on show. */
  async function failedLoad() {
    store.listMonth.mockRejectedValueOnce(new Error(FAILED));
    const onToast = renderView({ transactions: [spend("t1", null, 100)] });
    // renderView sets the lasting answer; the rejection queued above goes first.
    expect(await screen.findByText(FAILED)).toBeInTheDocument();
    return onToast;
  }

  // R-221, D-62.
  it("shows the budget when Try again succeeds after a failed load", async () => {
    const onToast = await failedLoad();

    click("Try again");
    expect(await screen.findByText("payee t1")).toBeInTheDocument();
    expect(screen.getByText("By envelope")).toBeInTheDocument();
    expect(screen.queryByText(FAILED)).not.toBeInTheDocument();
    expect(tryAgain()).not.toBeInTheDocument();
    expect(onToast).not.toHaveBeenCalled();
  });

  // R-221: without accounts, a successful reload ends on the setup screen.
  it("shows the setup screen when Try again succeeds and there are no accounts", async () => {
    store.listEnvelopes.mockRejectedValueOnce(new Error(FAILED));
    renderView({ accounts: [] });
    expect(await screen.findByText(FAILED)).toBeInTheDocument();

    click("Try again");
    expect(await setupScreen()).toBeInTheDocument();
    expect(screen.queryByText(FAILED)).not.toBeInTheDocument();
    expect(tryAgain()).not.toBeInTheDocument();
  });

  // R-221, D-62: a failed reload keeps the first error and reports its own in one toast.
  it("keeps the error screen and sends one toast when Try again fails", async () => {
    const onToast = await failedLoad();
    store.listMonth.mockRejectedValue(new Error("reload budget: boom"));

    click("Try again");
    await waitFor(() => expect(onToast).toHaveBeenCalled());
    await act(async () => {});
    expect(onToast.mock.calls).toEqual([["reload budget: boom"]]);
    expect(screen.getByText(FAILED)).toBeInTheDocument();
    expect(tryAgain()).toBeInTheDocument();
    expect(screen.queryByText("By envelope")).not.toBeInTheDocument();
  });

  // R-221: the reload after a run is of November, the month on show.
  it("leaves the error screen when a run ends well and the month on show reloads", async () => {
    const { resolve } = await startFilteredRun();
    store.listMonth.mockRejectedValue(new Error(FAILED));
    click("Close");
    click("Previous month");
    expect(await screen.findByText(FAILED)).toBeInTheDocument();
    store.listMonth.mockResolvedValue([spend("n1", null, 100)]);

    await act(async () => resolve({}));
    expect(await screen.findByText("payee n1")).toBeInTheDocument();
    expect(screen.getByText("November 2026")).toBeInTheDocument();
    expect(screen.queryByText(FAILED)).not.toBeInTheDocument();
    expect(store.listMonth.mock.lastCall).toEqual(["u1", "2026-11"]);
  });

  // R-221, R-220: the December reload of a run answers after November has failed.
  it("keeps the error of November when a reload of December succeeds late", async () => {
    const { resolve } = await startFilteredRun();
    let answerDecember;
    const december = new Promise((done) => { answerDecember = done; });
    store.listMonth.mockImplementation(async (_u, month) => {
      if (month === "2026-12") return december;
      throw new Error(FAILED);
    });

    await act(async () => resolve({}));
    expect(store.listMonth.mock.lastCall).toEqual(["u1", "2026-12"]);
    click("Close");
    click("Previous month");
    expect(await screen.findByText(FAILED)).toBeInTheDocument();

    await act(async () => answerDecember([spend("d1", null, 100)]));
    expect(screen.getByText(FAILED)).toBeInTheDocument();
    expect(tryAgain()).toBeInTheDocument();
    expect(screen.queryByText("payee d1")).not.toBeInTheDocument();
  });
});

// R-147, S1-X22, S1-X17.
describe("application name", () => {
  it.each([
    ["page title", indexHtml.match(/<title>(.*)<\/title>/)?.[1]],
    ["manifest name", viteConfig.match(/manifest:\s*{\s*name:\s*"([^"]*)"/)?.[1]],
  ])("does not name YNAB in the %s", (_place, name) => {
    expect(name).toContain("Altitude");
    expect(name).not.toMatch(/ynab|you need a budget/i);
  });
});
