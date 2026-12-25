/** The phone layout's own words (Android and iOS), apart from upstream's messages. */
export const PhoneMessages = {
  // The chat bar's button for the Games page's list of games, and with games added on a phone those to play offline.
  mods: () => "Mods",
  games: () => "Games",
  /** A phone's Add game (android/other_games.ts): the game is in the list's Games, a tap plays it. */
  gameAdded: (name: string) => `Added ${name}. It's in Games: tap it to play.`,
  gameThere: (name: string) => `${name} is already in your Games.`,
  settings: () => "Settings",
  openLatestIosRelease: () => "Open the latest iOS release",
  openingLatestIosRelease: () => "Opening the latest iOS release...",
};
