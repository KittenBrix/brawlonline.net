import { countryName } from "@common/profile";
import TableCell from "@mui/material/TableCell";
import TableHead from "@mui/material/TableHead";
import TableRow from "@mui/material/TableRow";
import React from "react";

import { Flag } from "@/components/flag/flag";
import { CharacterIcon } from "@/components/profile/character_icon";
import { RankBadge } from "@/components/rank_badge/rank_badge";
import { UserName } from "@/components/user_name/user_name";
import { formatRating } from "@/lib/ranked_format";
import type { LeaderboardEntry } from "@/services/backend/types";

import { LeaderboardCompactMessages as CompactMessages } from "./leaderboard_compact.messages";
import compactStyles from "./leaderboard_compact.module.css";
import { LeaderboardPageMessages as Messages } from "./leaderboard_page.messages";
import styles from "./leaderboard_page.module.css";

/**
 * The Android app's leaderboard (src/android/phone/leaderboard_page.tsx gives it true). A phone held upright has about
 * 350 px for the table; the six columns' fixed widths came to 488 px, so the player's column ("the rest") was 0 px wide
 * and no name showed (bug reports #640, #655). Held sideways the six columns left the player's 0 px as well. Compact
 * keeps position, player (the rank badge before the name), main and rating, drops the record and adds the win rate.
 *
 * Kept in its own files so an upstream change to leaderboard_page.tsx merges cleanly: that file only asks this
 * context and returns these components when it is set.
 */
export const LeaderboardCompactContext = React.createContext(false);

export function LeaderboardCompactColumns() {
  return (
    <colgroup>
      <col style={{ width: 72 }} />
      <col />
      <col style={{ width: 40 }} />
      <col style={{ width: 64 }} />
      <col style={{ width: 52 }} />
    </colgroup>
  );
}

export function LeaderboardCompactHead() {
  return (
    <TableHead>
      <TableRow>
        <TableCell>{Messages.position()}</TableCell>
        <TableCell>{Messages.player()}</TableCell>
        <TableCell />
        <TableCell align="right">{Messages.rating()}</TableCell>
        <TableCell align="right" sx={{ whiteSpace: "nowrap", paddingLeft: "4px" }}>
          {CompactMessages.winRate()}
        </TableCell>
      </TableRow>
    </TableHead>
  );
}

/** One player's row. `change` is the page's own position change (PositionChange), passed in to keep imports one way. */
export function LeaderboardCompactRow({
  entry,
  isMe,
  stuck,
  change,
}: {
  entry: LeaderboardEntry;
  isMe?: boolean;
  stuck?: "top" | "bottom" | null;
  change: React.ReactNode;
}) {
  const strong = isMe ? { fontWeight: "bold" } : undefined;
  // The top three get a medal colour and a bigger name (compactStyles.top1..3).
  const pos = entry.position ?? 0;
  const top = pos >= 1 && pos <= 3 ? compactStyles[`top${pos}`] : undefined;
  return (
    <TableRow
      data-me={isMe || undefined}
      data-stuck={stuck ?? undefined}
      className={[isMe ? styles.meRow : "", top ?? ""].join(" ").trim() || undefined}
    >
      <TableCell className={compactStyles.compactPos} sx={{ whiteSpace: "nowrap", ...strong }}>
        <span className={compactStyles.posNum}>{entry.position}</span>
        {change}
      </TableCell>
      <TableCell className={styles.playerCell} sx={{ paddingY: "6px", ...strong }}>
        <span className={compactStyles.compactPlayer}>
          <RankBadge rank={entry.rank} setsToPlace={entry.setsToPlace} size="small" />
          <span className={compactStyles.compactName}>
            <span className={`${styles.player} ${compactStyles.player}`}>
              {entry.country && <Flag code={entry.country} height={11} title={countryName(entry.country)} />}
              <UserName user={entry} showCode={false} profileLink={true} badgePlace="leaderboard" />
            </span>
            <span className={`${styles.code} ${compactStyles.code}`} data-testid="leaderboard-code">
              {entry.connectCode}
            </span>
          </span>
        </span>
      </TableCell>
      <TableCell sx={{ paddingX: "4px", paddingY: "2px" }}>
        {(entry.main || entry.mainIcon) && (
          <CharacterIcon character={entry.main ?? ""} icon={entry.mainIcon} iconLabel={entry.mainIconLabel} size={24} />
        )}
      </TableCell>
      <TableCell align="right" sx={{ whiteSpace: "nowrap", paddingLeft: "4px", ...strong }}>
        {formatRating(entry.rating)}
      </TableCell>
      <TableCell
        align="right"
        title={CompactMessages.winRateTooltip(entry.wins, entry.losses)}
        sx={{ whiteSpace: "nowrap", paddingLeft: "4px", ...strong }}
      >
        {formatWinRate(entry.wins, entry.losses)}
      </TableCell>
    </TableRow>
  );
}

/** Sets won of those played, as a whole percent ("62%"; "-" before any). */
export function formatWinRate(wins: number, losses: number): string {
  const played = wins + losses;
  return played > 0 ? `${Math.round((wins / played) * 100)}%` : "-";
}
