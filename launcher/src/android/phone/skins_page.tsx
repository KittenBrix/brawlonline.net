// skins_page.tsx - the Skins page in the Android app: upstream's page as it is, marked for its rules in phone.css. The
// parts of it that differ on a phone are in skins_parts.tsx (README.md beside this file; webpack.config.android.ts).
import log from "electron-log";
import React from "react";

import { stopPlayer } from "@/pages/music/player";
import { SkinsPage as UpstreamSkinsPage } from "@/pages/skins/skins_page";

import { pickFiles } from "./skins_parts";

// eslint-disable-next-line import/export
export * from "@/pages/skins/skins_page";

// (iOS has this bundle too, and its page is upstream's.)
const IOS = window.launcher?.bootstrap?.isTauriMobile === true; // the Tauri apps (iOS, Tauri Android)

/** A file input of the page (the Music tab's, in dialogs too) asks the app's picker: a web page's gives no paths. */
export function pickForInput(event: MouseEvent) {
  const input = event.target;
  if (!(input instanceof HTMLInputElement) || input.type !== "file") {
    return;
  }
  event.preventDefault();
  void pickFiles()
    .then((files) => {
      if (files.length > 0) {
        Object.defineProperty(input, "files", { value: files, configurable: true });
        input.dispatchEvent(new Event("change", { bubbles: true }));
      }
    })
    .catch((e) => log.warn("The files could not be picked", e));
}

/** A game that starts, or another app, takes the screen: the song stops. */
const stopWhenHidden = () => {
  if (document.hidden) {
    stopPlayer();
  }
};

const PhoneSkinsPage = (props: React.ComponentProps<typeof UpstreamSkinsPage>) => {
  React.useEffect(() => {
    document.addEventListener("click", pickForInput, true);
    document.addEventListener("visibilitychange", stopWhenHidden);
    return () => {
      document.removeEventListener("click", pickForInput, true);
      document.removeEventListener("visibilitychange", stopWhenHidden);
    };
  }, []);
  return (
    <div className="android-skins">
      <UpstreamSkinsPage {...props} />
    </div>
  );
};

// eslint-disable-next-line import/export
export const SkinsPage = IOS ? UpstreamSkinsPage : PhoneSkinsPage;
