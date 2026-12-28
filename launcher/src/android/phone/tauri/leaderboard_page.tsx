// leaderboard_page.tsx - the Leaderboard page in the Tauri Android app: upstream's page with its compact rows, as in the
// older app (../leaderboard_page.tsx, README.md there). The Tauri apps' bundle uses this module wherever the app imports
// @/pages/leaderboard/leaderboard_page (phone_layout.ts); this file's own import of it is upstream's.
import React from "react";

import { LeaderboardCompactContext } from "@/pages/leaderboard/leaderboard_compact";
import { LeaderboardPage as UpstreamLeaderboardPage } from "@/pages/leaderboard/leaderboard_page";

import { TAURI_ANDROID } from "./tauri_android";

// eslint-disable-next-line import/export -- this file's own export wins over the star export's (as in ../play_page.tsx)
export * from "@/pages/leaderboard/leaderboard_page";

// eslint-disable-next-line import/export
export const LeaderboardPage = React.memo(function LeaderboardPage() {
  return (
    <LeaderboardCompactContext.Provider value={TAURI_ANDROID}>
      <UpstreamLeaderboardPage />
    </LeaderboardCompactContext.Provider>
  );
});
