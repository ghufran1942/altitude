import { describe, expect, it } from "vitest";
import { PRAYERS, nextPrayer, prayerTimesFor } from "./prayerTimes.js";

/* No reference tables here: the checks are physical facts that any correct
   result must meet, plus solar noon, which is easy to work out by hand. */

const MAKKAH = { lat: 21.4225, lon: 39.8262, method: "makkah" };
const LONDON = { lat: 51.5072, lon: -0.1276 };

const minutesUtc = (d) => d.getUTCHours() * 60 + d.getUTCMinutes();

describe("prayerTimesFor", () => {
  it("returns null without a location", () => {
    expect(prayerTimesFor("2026-03-20", {})).toBe(null);
  });

  it.each([
    ["Makkah, equinox", "2026-03-20", MAKKAH],
    ["London, midsummer", "2026-06-21", LONDON],
    ["London, midwinter", "2026-12-21", LONDON],
  ])("%s: the times come in the order of the day", (_name, day, loc) => {
    const t = prayerTimesFor(day, loc);
    const order = ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"].map((id) => t[id]);
    order.forEach((d) => expect(d).toBeInstanceOf(Date));
    for (let i = 1; i < order.length; i++) expect(order[i].getTime()).toBeGreaterThan(order[i - 1].getTime());
    expect(t.tahajjud.getTime()).toBeLessThan(t.fajr.getTime());
  });

  it("Zuhr is just after solar noon (Makkah, equinox ≈ 09:28 UTC)", () => {
    // 12:00 − 39.83°/15 = 09:20:41 UTC, plus about 7.5 min equation of time.
    const z = minutesUtc(prayerTimesFor("2026-03-20", MAKKAH).dhuhr);
    expect(Math.abs(z - (9 * 60 + 29))).toBeLessThanOrEqual(3);
  });

  it("London: a long day in June, a short one in December", () => {
    const len = (day) => {
      const t = prayerTimesFor(day, LONDON);
      return (t.maghrib - t.sunrise) / 3600000;
    };
    expect(len("2026-06-21")).toBeGreaterThan(16);
    expect(len("2026-12-21")).toBeLessThan(8);
  });

  it("Hanafi Asr is later than standard Asr", () => {
    const std = prayerTimesFor("2026-03-20", MAKKAH).asr;
    const han = prayerTimesFor("2026-03-20", { ...MAKKAH, madhab: "hanafi" }).asr;
    expect(han.getTime()).toBeGreaterThan(std.getTime());
  });
});

describe("nextPrayer", () => {
  it("finds the next prayer today, then rolls over to tomorrow", () => {
    const t = prayerTimesFor("2026-03-20", MAKKAH);
    const justAfterZuhr = new Date(t.dhuhr.getTime() + 60000);
    expect(nextPrayer(justAfterZuhr, "2026-03-20", "2026-03-21", MAKKAH).id).toBe("asr");
    const lateNight = new Date(t.isha.getTime() + 60000);
    const n = nextPrayer(lateNight, "2026-03-20", "2026-03-21", MAKKAH);
    expect(PRAYERS.map((p) => p.id)).toContain(n.id);
    expect(n.at.getTime()).toBeGreaterThan(lateNight.getTime());
  });
});
