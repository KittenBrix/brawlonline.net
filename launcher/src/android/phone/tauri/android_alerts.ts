// android_alerts.ts - phone notifications in the Tauri Android app. The page's own module asks the older Android app's
// bridge, which this app doesn't have; here the app's own calls answer (src-tauri/app/src/mobile/android/phone.rs).
import log from "electron-log";

import { gameOpenNow } from "@/lib/dolphin/use_dolphin_store";
import * as upstream from "@/lib/social/android_alerts";

import { TAURI_ANDROID } from "./tauri_android";

// Everything else that module exports, as it is (a module's own export wins over a star export).
/* eslint-disable import/export */
export * from "@/lib/social/android_alerts";

export function androidAlert(alert: Parameters<typeof upstream.androidAlert>[0]) {
  if (!TAURI_ANDROID) {
    return upstream.androidAlert(alert);
  }
  // None while a game is open: they'd pop up over it.
  if (!gameOpenNow()) {
    window.launcher.engines.notify(alert).catch(log.warn);
  }
}

export function androidAskNotifications() {
  if (!TAURI_ANDROID) {
    return upstream.androidAskNotifications();
  }
  window.launcher.engines.notifyPermission().catch(log.warn);
}

export function setAndroidAlerts(on: boolean) {
  upstream.setAndroidAlerts(on);
  if (TAURI_ANDROID) {
    window.launcher.engines.keepOnline(on).catch(log.warn);
  }
}
