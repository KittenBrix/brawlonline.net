// play_page.tsx - the Play page in the Android app: upstream's page as it is, with the phone's part added from here
// (README.md beside this file). The Android bundle uses this module wherever the app imports
// @/pages/play/play_page (webpack.config.android.ts); this file's own import of it is upstream's.
import React from "react";

import { ModsControllerMenu } from "@/pages/home/mods/mods_controller_menu";
import { PlayPage as UpstreamPlayPage } from "@/pages/play/play_page";

import { PageSlot } from "./page_slot";

// Everything else the page module exports, as it is. Its PlayPage is shadowed by this file's (a module's own export
// wins over a star export), which the import plugin reports as a duplicate.
// eslint-disable-next-line import/export
export * from "@/pages/play/play_page";

/**
 * The Games page's controller menu beside Launch too (under it where it doesn't fit: phone.css), to set up and remap a
 * controller before playing. At every width: a handheld held sideways, or a smaller Interface size, is wider than
 * usePhoneLayout's.
 */
// eslint-disable-next-line import/export
export const PlayPage = React.memo(function PlayPage() {
  return (
    <>
      <UpstreamPlayPage />
      <PageSlot into="play_page__head" className="android-play-controller">
        <ModsControllerMenu />
      </PageSlot>
    </>
  );
});
