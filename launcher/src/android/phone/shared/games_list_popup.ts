import React from "react";

/** Where the games list goes while the Games page is only there for it (mods_popup.tsx); null on the Games page. */
export const GamesListPopup = React.createContext<HTMLElement | null>(null);
