// leaderboard_page.tsx - the Leaderboard page in the Android app: upstream's page inside the compact context, so its
// table uses the compact rows (pages/leaderboard/leaderboard_compact.tsx) held upright or sideways. Its layout on a
// phone held upright is in phone.css. The Android bundle uses this module wherever the app imports
// @/pages/leaderboard/leaderboard_page (webpack.config.android.ts); this file's own import of it is upstream's.
import React from "react";

import { LeaderboardCompactContext } from "@/pages/leaderboard/leaderboard_compact";
import { LeaderboardPage as UpstreamLeaderboardPage } from "@/pages/leaderboard/leaderboard_page";

// Everything else the page module exports, as it is. Its LeaderboardPage is shadowed by this file's (a module's own
// export wins over a star export), which the import plugin reports as a duplicate.
// eslint-disable-next-line import/export
export * from "@/pages/leaderboard/leaderboard_page";

// eslint-disable-next-line import/export
export const LeaderboardPage = React.memo(function LeaderboardPage() {
  return (
    <LeaderboardCompactContext.Provider value={true}>
      <UpstreamLeaderboardPage />
    </LeaderboardCompactContext.Provider>
  );
});
