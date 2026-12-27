/** The phone layout's own words (Android and iOS), apart from upstream's messages. */
export const PhoneMessages = {
  // The chat bar's button for the Games page's list of games, and with games added on a phone those to play offline.
  mods: () => "Mods",
  games: () => "Games",
  /** A phone's Add game (android/other_games.ts): the game is in the list's Games, a tap plays it. */
  gameAdded: (name: string) => `Added ${name}. It's in Games: tap it to play.`,
  gameThere: (name: string) => `${name} is already in your Games.`,
  settings: () => "Settings",
  /** In place of "Failed to find Game Dolphin" in the apps without a Dolphin (dolphin_words.ts). */
  gameFilesFailed: () => "Project+'s files could not be set up. Check your connection and restart the launcher.",
  /** EmissaryRecomp's own exit codes, in the apps without a Dolphin (dolphin_words.ts). */
  graphicsLost: () =>
    "The game closed because the device's graphics kept resetting. Close other apps and try again. If it keeps happening, please send a bug report.",
  noGraphics: (api: string) =>
    `The game can't start on this device: it needs ${api}, which the device's graphics don't have or could not start.`,
  openLatestIosRelease: () => "Open the latest iOS release",
  openingLatestIosRelease: () => "Opening the latest iOS release...",
};
