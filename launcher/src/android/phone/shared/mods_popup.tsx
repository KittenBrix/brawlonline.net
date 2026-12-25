// mods_popup.tsx - the Mods button on any page: the Games page's list of games over the page shown, without going to the
// Games page. A game picked there opens on the Games page; an added game (the green Games list) plays offline from here.
// On the Games page its own list opens instead (games_rail.tsx).
import React from "react";
import { createPortal } from "react-dom";
import { useMatch } from "react-router-dom";

import { useGamesListOpen } from "@/app/shell/rail_slot";
import { ModsTab } from "@/pages/home/mods/mods_tab";

import { GamesListPopup } from "./games_list_popup";

type Place = { top: number; left: number; width: number; height: number };

export const PhoneModsPopup = () => {
  const open = useGamesListOpen();
  const onGames = useMatch("/main/other-games/*") != null;
  return open && !onGames ? <Popup /> : null;
};

/** Over the page (<main>), not the chat bar under it: in the column they share, where <main> is. */
const Popup = () => {
  const main = document.querySelector("main");
  const column = main?.parentElement;
  const [place, setPlace] = React.useState<Place | null>(null);
  const [popup, setPopup] = React.useState<HTMLElement | null>(null);
  React.useLayoutEffect(() => {
    if (!main) {
      return;
    }
    const measure = () =>
      setPlace({ top: main.offsetTop, left: main.offsetLeft, width: main.offsetWidth, height: main.offsetHeight });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(main);
    return () => observer.disconnect();
  }, [main]);
  if (!column || !place) {
    return null;
  }
  return createPortal(
    <div ref={setPopup} className="phone-mods-popup" style={place} data-testid="phone-mods-popup">
      {/* The Games page itself, unseen, keeps the list: its GamesRail puts the list in the popup. */}
      {popup && (
        <GamesListPopup.Provider value={popup}>
          <div style={{ display: "none" }}>
            <ModsTab />
          </div>
        </GamesListPopup.Provider>
      )}
    </div>,
    column,
  );
};
