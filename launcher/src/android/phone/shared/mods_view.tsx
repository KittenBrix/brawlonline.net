// mods_view.tsx - the Games page in the phone apps (README.md beside this file): upstream's page, with Add game in its
// head (the games list has no Add buttons on a phone). The phone bundles use this module wherever the app imports
// ./mods_view; this file's own import of it is upstream's.
import AddRoundedIcon from "@mui/icons-material/AddRounded";
import Button from "@mui/material/Button";
import React from "react";

import { setGamesListOpen, setOfflineGamesShown } from "@/app/shell/rail_slot";
import { useToasts } from "@/lib/hooks/use_toasts";
import { ModsMessages } from "@/pages/home/mods/mods.messages";
import type { ModsViewProps } from "@/pages/home/mods/mods_view";
import { ModsView as UpstreamModsView } from "@/pages/home/mods/mods_view";
import { useServices } from "@/services";

import { PageSlot } from "../page_slot";
import { GamesListPopup } from "./games_list_popup";
import { PhoneMessages } from "./phone.messages";

// Everything else the module exports, as it is (a module's own export wins over a star export).
// eslint-disable-next-line import/export
export * from "@/pages/home/mods/mods_view";

/**
 * Android's Add game: its file picker, then the disc's header (android/other_games.ts). The game added (or already
 * there) is said, and the list opens on the added games, where a tap plays it: without that, an added game sat behind
 * the list's Games switch and players thought Add game did nothing.
 */
function useAddGame(props: ModsViewProps): () => void {
  const { modsService } = useServices();
  const { showSuccess, showError } = useToasts();
  const mounted = React.useRef(true);
  React.useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  if (window.launcher?.bootstrap?.isTauriMobile) {
    return props.onAddBuild;
  }
  return () => {
    const had = new Set((props.state?.builds ?? []).map((b) => b.id));
    void modsService
      .addBuild({ name: "", discPath: "", launcherPath: null, sdPath: null })
      .then((build) => {
        if (!mounted.current) {
          return;
        }
        showSuccess(had.has(build.id) ? PhoneMessages.gameThere(build.name) : PhoneMessages.gameAdded(build.name));
        setGamesListOpen(true);
        setOfflineGamesShown(true);
      })
      .catch((err: unknown) => {
        if (!String(err).includes("No game picked")) {
          showError(err);
        }
      });
  };
}

const PhoneModsView = (props: ModsViewProps) => {
  const addGame = useAddGame(props);
  const listOnly = React.useContext(GamesListPopup) !== null;
  return (
    <>
      <UpstreamModsView {...props} onAddBuild={addGame} />
      {!listOnly && (
        <PageSlot into="mods__headControls" className="phone-add-game">
          <Button
            size="small"
            variant="outlined"
            color="inherit"
            startIcon={<AddRoundedIcon />}
            onClick={addGame}
            data-testid="phone-add-game"
          >
            {ModsMessages.addBuild()}
          </Button>
        </PageSlot>
      )}
    </>
  );
};

// eslint-disable-next-line import/export
export const ModsView = window.launcher?.bootstrap?.isAndroid === true ? PhoneModsView : UpstreamModsView;
