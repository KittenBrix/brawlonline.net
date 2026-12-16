// use_shown_version.ts - the version the sidebar shows under the logo. The desktop's is the launcher's (__VERSION__).
// The Android app's launcher is stamped with the desktop release it matches (what matchmaking checks), so the phone's
// own release (0.2.49-1, 0.2.49-2: android.yml's versionName, which the app reports in android:systemInfo) is read
// from the app, so players and bug reports can tell the phone's updates apart.
import { useEffect, useState } from "react";

/** "v0.2.49-1" from the app's versionName; a test build's ("0.2.49-test-suggestions") is "v0.2.49 test". */
export function phoneVersionLabel(name: unknown, fallback: string): string {
  const m = typeof name === "string" ? /^(\d+\.\d+\.\d+)(?:-(\d+))?(-.+)?$/.exec(name.trim()) : null;
  if (!m) {
    return `v${fallback}`;
  }
  return `v${m[1]}${m[2] ? `-${m[2]}` : ""}${m[3] ? " test" : ""}`;
}

let asked: Promise<string> | null = null;

export function useShownVersion(): string {
  const android = window.electron?.bootstrap?.isAndroid === true;
  const [label, setLabel] = useState(`v${__VERSION__}`);
  useEffect(() => {
    const callApp = (window as any).__androidLauncher?.callApp as
      | ((name: string, args: object) => Promise<{ appVersion?: string }>)
      | undefined;
    if (!android || !callApp) {
      return;
    }
    asked ??= callApp("android:systemInfo", {})
      .then((info) => phoneVersionLabel(info?.appVersion, __VERSION__))
      .catch(() => `v${__VERSION__}`);
    let live = true;
    void asked.then((l) => live && setLabel(l));
    return () => {
      live = false;
    };
  }, [android]);
  return label;
}
