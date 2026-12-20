import { describe, expect, it } from "vitest";
import { centsToInput, money, moneySigned, parseMoney } from "./money.js";
import {
  accountBalance, envelopeSpending, importHash, isIncome, monthSummary, netWorth, normalizeDate, parseCsv,
} from "./budget.js";
import { payDateIn, payDatesBetween, paycheckRows, splitAmount } from "./paycheck.js";

describe("money", () => {
  it.each([
    ["$1,234.56", 123456],
    ["(12.30)", -1230],
    ["-45", -4500],
    ["45-", -4500],
    ["1.234,56", 123456],
    ["1 234,56", 123456],
    ["12,34", 1234],
    ["1,234", 123400],
    ["0.5", 50],
    [12.345, 1235],
    ["", null],
    ["abc", null],
    [null, null],
  ])("parseMoney(%j) = %j", (input, cents) => {
    expect(parseMoney(input)).toBe(cents);
  });

  it("formats cents", () => {
    expect(money(123456)).toBe("$1,234.56");
    expect(money(-500)).toBe("-$5.00");
    expect(moneySigned(2000)).toBe("+$20.00");
    expect(moneySigned(-2000)).toBe("−$20.00");
    expect(moneySigned(0)).toBe("$0.00");
    expect(centsToInput(-1205)).toBe("12.05");
    expect(centsToInput(null)).toBe("");
  });
});

const tx = (o) => ({ kind: "normal", envelope_id: null, transfer_account_id: null, ...o });

describe("budget", () => {
  it("a positive row with an envelope is a refund, not income", () => {
    expect(isIncome(tx({ amount_cents: 100 }))).toBe(true);
    expect(isIncome(tx({ amount_cents: 100, envelope_id: "food" }))).toBe(false);
  });

  it("monthSummary leaves out transfers and starting balances", () => {
    const s = monthSummary([
      tx({ amount_cents: 5000 }),
      tx({ amount_cents: -1200, envelope_id: "food" }),
      tx({ amount_cents: 200, envelope_id: "food" }),     // refund
      tx({ amount_cents: -300, kind: "transfer" }),
      tx({ amount_cents: -9999, kind: "starting" }),
    ]);
    expect(s).toEqual({ income: 5000, spent: 1000, net: 4000, count: 5 });
  });

  it("a transfer moves both accounts", () => {
    const rows = [
      tx({ account_id: "chk", amount_cents: 5000 }),
      tx({ account_id: "chk", amount_cents: -300, kind: "transfer", transfer_account_id: "card" }),
      tx({ account_id: "card", amount_cents: -2000, kind: "starting" }),
    ];
    expect(accountBalance("chk", rows)).toBe(4700);
    expect(accountBalance("card", rows)).toBe(-1700);
    const nw = netWorth([
      { id: "chk", kind: "checking", on_budget: true },
      { id: "card", kind: "credit", on_budget: true },
    ], rows);
    expect(nw).toEqual({ onBudget: 3000, offBudget: 0, debt: -1700, total: 3000 });
  });

  it("envelopeSpending nets refunds and adds an Unassigned row", () => {
    const rows = envelopeSpending(
      [{ id: "food", name: "Food" }, { id: "fun", name: "Fun", archived: true }],
      [
        tx({ amount_cents: -1200, envelope_id: "food" }),
        tx({ amount_cents: 200, envelope_id: "food" }),
        tx({ amount_cents: -50 }),
      ],
    );
    expect(rows.map((r) => [r.envelope.id, r.spent])).toEqual([["food", 1000], ["__unassigned", 50]]);
  });

  it("parseCsv handles quotes, commas, escapes, CRLF and a BOM", () => {
    const rows = parseCsv('\uFEFFDate,Payee,Amount\r\n2026-01-02,"Shop, Inc ""A""",-12.30\r\n\r\n');
    expect(rows).toEqual([["Date", "Payee", "Amount"], ["2026-01-02", 'Shop, Inc "A"', "-12.30"]]);
  });

  it.each([
    ["2026-1-2", "2026-01-02"],
    ["01/02/2026", "2026-01-02"],
    ["25/12/2026", "2026-12-25"],
    ["3.4.26", "2026-03-04"],
    ["", null],
  ])("normalizeDate(%j) = %j", (input, out) => {
    expect(normalizeDate(input)).toBe(out);
  });

  it("importHash ignores payee case and spacing; seq tells repeats apart", () => {
    const a = importHash("acc", "2026-01-02", -500, "Train  Fare");
    expect(importHash("acc", "2026-01-02", -500, "train fare")).toBe(a);
    expect(importHash("acc", "2026-01-02", -500, "train fare", 1)).not.toBe(a);
    expect(importHash("other", "2026-01-02", -500, "train fare")).not.toBe(a);
  });
});

describe("paycheck", () => {
  it("payDateIn clamps to the end of the month", () => {
    expect(payDateIn(2026, 2, 31)).toBe("2026-02-28");
    expect(payDateIn(2024, 2, 30)).toBe("2024-02-29");
  });

  it("payDatesBetween lists paydays in range, oldest first", () => {
    const d = payDatesBetween([{ day: 15, amount_cents: 1 }, { day: 31, amount_cents: 2 }], "2026-01-20", "2026-03-15");
    expect(d.map((x) => x.date)).toEqual(["2026-01-31", "2026-02-15", "2026-02-28", "2026-03-15"]);
    expect(payDatesBetween([{ day: 1 }], "2026-02-01", "2026-01-01")).toEqual([]);
  });

  it("splitAmount always adds back up to the paycheck", () => {
    const parts = splitAmount(100001, [
      { account_id: "a", percent: 33 }, { account_id: "b", percent: 33 }, { account_id: "c", percent: 34 },
    ]);
    expect(parts.reduce((s, p) => s + p.amount_cents, 0)).toBe(100001);
    expect(splitAmount(1000, [{ account_id: "a", percent: 0 }])).toEqual([]);
    expect(splitAmount(0, [{ account_id: "a", percent: 100 }])).toEqual([]);
  });

  it("paycheckRows are income rows with stable hashes", () => {
    const rows = paycheckRows(
      { payee: "  ", splits: [{ account_id: "a", percent: 100 }] },
      { date: "2026-01-15", amount_cents: 240000 },
    );
    expect(rows).toEqual([expect.objectContaining({
      account_id: "a", amount_cents: 240000, payee: "Paycheck", envelope_id: null,
      kind: "normal", import_hash: "paycheck:2026-01-15:a",
    })]);
  });
});
