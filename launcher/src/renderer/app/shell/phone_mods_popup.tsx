/**
 * In the Android app (test build): the chat bar's Mods button opens the Games page's list of games over whatever page is
 * shown, without going to the Games page. A game picked there opens on the Games page; an added game (the green
 * Games list) plays offline from here. On the Games page the page's own list opens instead.
 */
import { useMatch } from "react-router-dom";

import { ModsTab } from "@/pages/home/mods/mods_tab";

import styles from "./players_rail.module.css";
import { useGamesListOpen } from "./rail_slot";

export const PhoneModsPopup = () => {
  // (Held sideways too: the rail's Mods button.)
  const android = window.electron.bootstrap.isAndroid === true;
  const open = useGamesListOpen();
  const onGames = useMatch("/main/other-games/*") != null;
  if (!android || !open || onGames) {
    return null;
  }
  return (
    <div className={styles.modsPopup} data-testid="phone-mods-popup">
      <ModsTab listOnly={true} />
    </div>
  );
};
