// games_rail.tsx - the list of games in the phone apps (README.md beside this file): upstream's games sidebar, held
// upright as a list over the page that the chat bar's Mods button opens (rail_slot.ts), so the rooms get the page's
// width. The games the player added on a phone (android/other_games.ts) are a list of their own, each played offline
// with a tap. The phone bundles use this module wherever the app imports ./games_rail; this file's own import of it is
// upstream's.
import FolderRoundedIcon from "@mui/icons-material/FolderRounded";
import SportsEsportsRoundedIcon from "@mui/icons-material/SportsEsportsRounded";
import { clsx } from "clsx";
import React from "react";
import { createPortal } from "react-dom";
import { useNavigate } from "react-router-dom";

import {
  setGamesListOpen,
  setOfflineGameCount,
  setOfflineGamesShown,
  useGamesListOpen,
  useOfflineGamesShown,
} from "@/app/shell/rail_slot";
import { usePhoneLayout } from "@/lib/hooks/use_phone_layout";
import type { GamesRailProps } from "@/pages/home/mods/games_rail";
import { GamesRail as UpstreamGamesRail } from "@/pages/home/mods/games_rail";

import { PageSlot } from "../page_slot";
import { GamesListPopup } from "./games_list_popup";
import { PhoneMessages } from "./phone.messages";

// Everything else the module exports, as it is (a module's own export wins over a star export).
// eslint-disable-next-line import/export
export * from "@/pages/home/mods/games_rail";

/** A game added on the phone, not one of the Games page's. */
const isAdded = (item: GamesRailProps["items"][number]) => item.build?.id.startsWith("phone:") === true;

const PhoneGamesRail = (props: GamesRailProps) => {
  const phone = usePhoneLayout();
  const popup = React.useContext(GamesListPopup);
  const navigate = useNavigate();
  const listOpen = useGamesListOpen();
  const added = React.useMemo(() => props.items.filter(isAdded), [props.items]);
  const mods = React.useMemo(() => props.items.filter((i) => !isAdded(i)), [props.items]);
  const addedShown = useOfflineGamesShown() && added.length > 0;
  React.useEffect(() => setOfflineGameCount(added.length), [added.length]);
  React.useEffect(() => {
    if (phone && !listOpen) {
      setOfflineGamesShown(false);
    }
  }, [phone, listOpen]);
  // Sideways, the rail's Mods button on the Games page opens the page's own sidebar.
  const { open, onToggle } = props;
  React.useEffect(() => {
    if (!phone && !popup && listOpen) {
      setGamesListOpen(false);
      if (!open) {
        onToggle();
      }
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [phone, listOpen]);
  // Closed again when the page goes (the Mods button opens it on the way here).
  React.useEffect(
    () => () => {
      setGamesListOpen(false);
      setOfflineGameCount(0);
      setOfflineGamesShown(false);
    },
    [],
  );

  const over = phone || popup !== null;
  if (over && !listOpen) {
    return null;
  }
  const rail = (
    <>
      {/* A tap beside the open list closes it. */}
      {over && <div className="phone-games-scrim" onClick={() => setGamesListOpen(false)} />}
      <UpstreamGamesRail
        {...props}
        items={addedShown ? added : mods}
        open={over || props.open}
        over={over || props.over}
        onToggle={over ? () => setGamesListOpen(false) : props.onToggle}
        onPick={(item) => {
          if (addedShown) {
            // The Games list: a tap plays the game offline.
            setGamesListOpen(false);
            props.onPlayOffline(item);
            return;
          }
          if (popup) {
            setGamesListOpen(false);
            navigate("/main/other-games", { state: { game: item.key } });
            return;
          }
          props.onPick(item);
          setGamesListOpen(false);
        }}
      />
      {/* Upright, the chat bar's Mods button switches between the two lists. */}
      {!phone && (over || props.open) && added.length > 0 && (
        <PageSlot into="games__railHead" className="phone-games-toggle-slot">
          <button
            type="button"
            className={clsx("phone-games-toggle", addedShown && "phone-games-toggle-on")}
            aria-pressed={addedShown}
            onClick={() => setOfflineGamesShown(!addedShown)}
            data-testid="games-rail-games-toggle"
          >
            {addedShown ? <FolderRoundedIcon fontSize="small" /> : <SportsEsportsRoundedIcon fontSize="small" />}
            {addedShown ? PhoneMessages.mods() : PhoneMessages.games()}
          </button>
        </PageSlot>
      )}
    </>
  );
  return popup ? createPortal(rail, popup) : rail;
};

// eslint-disable-next-line import/export
export const GamesRail = window.launcher?.bootstrap?.isAndroid === true ? PhoneGamesRail : UpstreamGamesRail;
