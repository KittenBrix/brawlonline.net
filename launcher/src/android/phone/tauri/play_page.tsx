// play_page.tsx - the Play page in the Tauri Android app with a Dolphin: upstream's page with the Games page's controller
// menu, which sets up a Dolphin's controllers, as in the older app (../play_page.tsx; not used from here: its import of
// upstream's page is this module in the Tauri apps' bundle). Without a Dolphin, and on iOS, upstream's own.
import React from "react";

import { usePhoneLayout } from "@/lib/hooks/use_phone_layout";
import { ModsControllerMenu } from "@/pages/home/mods/mods_controller_menu";
import { PlayPage as UpstreamPlayPage } from "@/pages/play/play_page";

import { PageSlot } from "../page_slot";
import { NO_DOLPHIN } from "../shared/no_dolphin";

// eslint-disable-next-line import/export -- this file's own export wins over the star export's (as in ../play_page.tsx)
export * from "@/pages/play/play_page";

const DolphinPlayPage = React.memo(function PlayPage() {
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

// eslint-disable-next-line import/export
export const PlayPage = NO_DOLPHIN ? UpstreamPlayPage : DolphinPlayPage;
