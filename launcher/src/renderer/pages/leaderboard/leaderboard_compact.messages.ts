/** The compact leaderboard's own words (leaderboard_compact.tsx), apart from the page's so an upstream change to those merges cleanly. */
export const LeaderboardCompactMessages = {
  winRate: () => "Win %",
  winRateTooltip: (wins: number, losses: number) => `${wins} wins, ${losses} losses`,
};
