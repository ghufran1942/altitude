import { beforeEach, describe, expect, it, vi } from "vitest";

/* Native reminders, with Capacitor mocked as an Android device. */

const ln = vi.hoisted(() => ({
  getPending: vi.fn(),
  cancel: vi.fn(),
  schedule: vi.fn(),
}));
vi.mock("@capacitor/core", () => ({
  Capacitor: { isNativePlatform: () => true, getPlatform: () => "android" },
}));
vi.mock("@capacitor/local-notifications", () => ({ LocalNotifications: ln }));

const { scheduleReminders, fireNotification } = await import("./notifications.js");

const at = new Date("2026-03-18T12:00:00Z");

describe("native reminders", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    ln.getPending.mockResolvedValue({ notifications: [
      { id: 1, extra: { kind: "habit" } },
      { id: 2, extra: { kind: "other" } },
    ] });
  });

  it("replaces only the app's own pending reminders", async () => {
    await scheduleReminders([{ id: 7, title: "Read", at, habitId: "h", dayKey: "2026-03-18" }]);
    expect(ln.cancel).toHaveBeenCalledWith({ notifications: [{ id: 1 }] });
  });

  it("schedules inexact alarms on the Android channel", async () => {
    // Exact alarms would open the "Alarms & reminders" screen on Android 12+.
    const res = await scheduleReminders([{ id: 7, title: "Read", at, habitId: "h", dayKey: "2026-03-18" }]);
    expect(res).toEqual({ scheduled: 1, native: true });
    const [n] = ln.schedule.mock.calls[0][0].notifications;
    expect(n).toMatchObject({ id: 7, title: "Read", channelId: "habit-reminders",
      isExactNotification: false, schedule: { at, allowWhileIdle: true } });
  });

  it("a test notification is inexact too", async () => {
    await fireNotification("Hello", "World");
    const [n] = ln.schedule.mock.calls[0][0].notifications;
    expect(n.isExactNotification).toBe(false);
  });
});
