// skins_page.tsx - the Skins page in the Tauri Android app: upstream's page, with the phone's tabs (.android-skins in
// ../phone.css), files from the app's own dialog, and nothing that only a Dolphin can do (skins_parts.tsx, skins.css).
// Skins are the desktop's own code there: they are put in as on a PC, so its words stay. (../skins_page.tsx is the older
// app's, whose bridge isn't in this bundle.)
import "./skins.css";

import React from "react";

import { stopPlayer } from "@/pages/music/player";
import { SkinsPage as UpstreamSkinsPage } from "@/pages/skins/skins_page";

import { pickForInput } from "./pick_for_input";
import { TAURI_ANDROID } from "./tauri_android";

// eslint-disable-next-line import/export -- this file's own export wins over the star export's (as in ../play_page.tsx)
export * from "@/pages/skins/skins_page";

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
    <div className="android-skins no-dolphin-skins">
      <UpstreamSkinsPage {...props} />
    </div>
  );
};

// eslint-disable-next-line import/export
export const SkinsPage = TAURI_ANDROID ? PhoneSkinsPage : UpstreamSkinsPage;
