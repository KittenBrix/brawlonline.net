// play_page.tsx - the Play page in the Android app: upstream's page as it is, with the phone's part added from here
// (README.md beside this file). The Android bundle uses this module wherever the app imports
// @/pages/play/play_page (webpack.config.android.ts); this file's own import of it is upstream's.
import React from "react";

import { usePhoneLayout } from "@/lib/hooks/use_phone_layout";
import { ModsControllerMenu } from "@/pages/home/mods/mods_controller_menu";
import { PlayPage as UpstreamPlayPage } from "@/pages/play/play_page";

import { PageSlot } from "./page_slot";

// Everything else the page module exports, as it is. Its PlayPage is shadowed by this file's (a module's own export
// wins over a star export), which the import plugin reports as a duplicate.
// eslint-disable-next-line import/export
export * from "@/pages/play/play_page";

/**
 * On a phone the Games page's controller menu under Launch too (on a line of its own: phone.css), to set up and remap
 * a controller before playing.
 */
// eslint-disable-next-line import/export
export const PlayPage = React.memo(function PlayPage() {
  const phone = usePhoneLayout();
  return (
    <>
      <UpstreamPlayPage />
      {phone && (
        <PageSlot into="play_page__head" className="android-play-controller">
          <ModsControllerMenu />
        </PageSlot>
      )}
    </>
  );
});
