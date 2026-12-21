// android_alerts.ts - phone notifications for what the launcher plays a sound for (Android only).
//
// The desktop has no system notifications: a DM or an invite plays a sound in the open window. On a phone the player is
// often in another app, so the Android app (EmissaryRecomp's LauncherNotifications.java, through LauncherBridge's
// `android:notify`) posts a notification for these, and only while the launcher isn't on screen; tapping it opens the
// app. Nothing happens on the desktop (no AndroidLauncherBridge).

import { gameOpenNow } from "@/lib/dolphin/use_dolphin_store";

type AndroidAlert = {
  /** The notification channel: chat (DMs), invites (invites and friend requests), match (a search found someone). */
  channel: "chat" | "invites" | "match";
  title: string;
  body: string;
  /** One notification per tag: a newer one with the same tag replaces it (a conversation's newest line). */
  tag: string;
};

export function androidAlert(alert: AndroidAlert) {
  const bridge = typeof window !== "undefined" ? window.AndroidLauncherBridge : undefined;
  // None while a game is open: they'd pop up over it (the launcher isn't on screen then).
  if (!bridge || gameOpenNow()) {
    return;
  }
  try {
    bridge.send("android:notify", JSON.stringify(alert));
  } catch {
    // An older app without android:notify logs it as unhandled; nothing to do here.
  }
}

/** The page asks once, after sign-in, for the notification permission (Android 13+ asks the player; older: no-op). */
export function androidAskNotifications() {
  window.AndroidLauncherBridge?.send("android:notifyPermission", "null");
}

const ALERTS_KEY = "androidAlerts";

/** The bell menu's switch (on by default): phone notifications and staying online in the background. */
export function androidAlertsOn(): boolean {
  return localStorage.getItem(ALERTS_KEY) !== "off";
}

/** Sets the switch and tells the app: on keeps the launcher online in the background (a quiet notification). */
export function setAndroidAlerts(on: boolean) {
  localStorage.setItem(ALERTS_KEY, on ? "on" : "off");
  window.AndroidLauncherBridge?.send("android:keepOnline", JSON.stringify({ on }));
}
