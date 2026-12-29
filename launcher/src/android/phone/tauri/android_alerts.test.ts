// @vitest-environment jsdom
// android_alerts.test.ts - the bell's switch and the notifications reach the Tauri Android app (android_alerts.ts).
import { beforeEach, expect, it, vi } from "vitest";

vi.mock("electron-log", () => ({ default: { warn: vi.fn(), error: vi.fn() } }));
const gameOpenNow = vi.fn();
vi.mock("@/lib/dolphin/use_dolphin_store", () => ({ gameOpenNow }));

const engines = { notify: vi.fn(), notifyPermission: vi.fn(), keepOnline: vi.fn() };
const ALERT = { channel: "chat", title: "Ann", body: "hi", tag: "dm-1" } as const;

const load = (bootstrap: object) => {
  Object.assign(window, { launcher: { bootstrap, engines } });
  return import("./android_alerts");
};

beforeEach(() => {
  vi.resetModules();
  vi.resetAllMocks();
  localStorage.clear();
  gameOpenNow.mockReturnValue(false);
  Object.values(engines).forEach((call) => call.mockResolvedValue({}));
});

it("notifies, asks for the permission and keeps the player online", async () => {
  const alerts = await load({ isAndroid: true, isTauriMobile: true });
  alerts.androidAlert(ALERT);
  expect(engines.notify).toHaveBeenCalledWith(ALERT);
  alerts.androidAskNotifications();
  expect(engines.notifyPermission).toHaveBeenCalledTimes(1);
  alerts.setAndroidAlerts(false);
  expect(engines.keepOnline).toHaveBeenLastCalledWith(false);
  expect(alerts.androidAlertsOn()).toBe(false);
  alerts.setAndroidAlerts(true);
  expect(engines.keepOnline).toHaveBeenLastCalledWith(true);
  expect(alerts.androidAlertsOn()).toBe(true);
});

it("doesn't notify over an open game", async () => {
  gameOpenNow.mockReturnValue(true);
  (await load({ isAndroid: true, isTauriMobile: true })).androidAlert(ALERT);
  expect(engines.notify).not.toHaveBeenCalled();
});

it("does nothing on iOS", async () => {
  const alerts = await load({ isTauriMobile: true, isIos: true });
  alerts.androidAlert(ALERT);
  alerts.androidAskNotifications();
  alerts.setAndroidAlerts(true);
  Object.values(engines).forEach((call) => expect(call).not.toHaveBeenCalled());
});
