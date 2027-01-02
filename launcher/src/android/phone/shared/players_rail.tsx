// players_rail.tsx - the players rail in the phone apps (README.md beside this file). Held upright its buttons are in the
// chat bar under the page and its panel opens over the page; held sideways it is a column with the friends' names and
// the Mods button. The phone bundles use this module wherever the app imports @/app/shell/players_rail; this file's own
// import of it is upstream's.
//
// copy-of: renderer/app/shell/players_rail.tsx PlayersRail 70bc86ac
// copy-of: renderer/app/shell/players_rail.tsx FoldedRail 3bda1a29
// copy-of: renderer/app/shell/players_rail.tsx FriendPicture 206654b6
import ChatBubbleOutlineRoundedIcon from "@mui/icons-material/ChatBubbleOutlineRounded";
import FolderRoundedIcon from "@mui/icons-material/FolderRounded";
import KeyboardDoubleArrowRightRoundedIcon from "@mui/icons-material/KeyboardDoubleArrowRightRounded";
import SportsEsportsRoundedIcon from "@mui/icons-material/SportsEsportsRounded";
import ButtonBase from "@mui/material/ButtonBase";
import IconButton from "@mui/material/IconButton";
import Tooltip from "@mui/material/Tooltip";
import useMediaQuery from "@mui/material/useMediaQuery";
import type { SocialPlayer } from "@social/types";
import { clsx } from "clsx";
import React, { useMemo, useState } from "react";
import { createPortal } from "react-dom";
import { useMatch } from "react-router-dom";

import { PlayersRail as UpstreamPlayersRail } from "@/app/shell/players_rail";
import styles from "@/app/shell/players_rail.module.css";
import {
  setGamesListOpen,
  setOfflineGamesShown,
  useDockSlot,
  useGamesListOpen,
  useOfflineGameCount,
  useOfflineGamesShown,
} from "@/app/shell/rail_slot";
import { ShellMessages as Messages } from "@/app/shell/shell.messages";
import { MainPicture } from "@/components/main_picture/main_picture";
import { useMainPictureUrl } from "@/components/profile/character_icon";
import { FriendsIcon } from "@/components/social/friend_icons";
import { GLOBAL_CHAT_FOLDED_KEY, GlobalChat } from "@/components/social/global_chat";
import { SocialMessages } from "@/components/social/social.messages";
import { TwitchGlyph } from "@/components/twitch/twitch";
import { useLocalStorage } from "@/lib/hooks/use_local_storage";
import { usePhoneLayout } from "@/lib/hooks/use_phone_layout";
import { useGlobalUnread } from "@/lib/social/global_chat_seen";
import { useFriendUids } from "@/lib/social/use_friends";
import { useSocial } from "@/lib/social/use_social";
import { useTwitchStreams } from "@/lib/twitch/use_twitch";
import { type PanelTab, OnlinePlayers, TAB_KEY } from "@/pages/home/overview/online_players/online_players";
import { TournamentRail } from "@/pages/tournaments/tournament_rail";

import { PhoneModsPopup } from "./mods_popup";
import { PhoneMessages } from "./phone.messages";

/** The player's choice, remembered on this phone: `auto` folds the rail in a narrow window. */
type RailChoice = "auto" | "open" | "folded";
const RAIL_KEY = "PLAYERS_RAIL";
/** Its width open: upstream's least (no edge to drag here, which a finger scrolling beside it would catch). */
const OPEN_WIDTH = 272;
/** Narrower than this, the rail folds by itself (until the player opens it). */
const NARROW = "(max-width: 1149px)";

const PhonePlayersRail = React.memo(function PhonePlayersRail() {
  const [choice, setChoice] = useLocalStorage<RailChoice>(RAIL_KEY, "auto");
  const narrow = useMediaQuery(NARROW);
  const folded = choice === "folded" || (choice === "auto" && narrow);
  // On a phone the rail is no column: its buttons are in the chat bar under the page, and its panel opens over the page.
  const phone = usePhoneLayout();
  const [phoneOpen, setPhoneOpen] = useState(false);
  const dockSlot = useDockSlot();
  // The global chat under the list (docs/design/global-chat.md), once the social stream is set up.
  const chatOn = useSocial((s) => s.state.status !== "off");
  // on a tournaments page the rail is that tournaments feed and people, same as desktop
  const tournament = useMatch("/main/tournaments/:code/*")?.params.code;
  const open = () => (phone ? setPhoneOpen(true) : setChoice("open"));
  // The panel reads its tab from this computer's storage when it mounts, which opening the rail does.
  const openOn = (tab: PanelTab) => {
    try {
      localStorage.setItem(TAB_KEY, JSON.stringify(tab));
    } catch {
      // Opens on the tab it had.
    }
    open();
  };
  const openChat =
    chatOn && !tournament
      ? () => {
          try {
            localStorage.setItem(GLOBAL_CHAT_FOLDED_KEY, JSON.stringify(false));
          } catch {
            // Opens folded as it was.
          }
          open();
        }
      : undefined;
  if (phone) {
    return (
      <>
        {dockSlot &&
          createPortal(<PhoneButtons onOpenFriends={() => openOn("friends")} onOpenChat={openChat} />, dockSlot)}
        {phoneOpen && (
          <>
            <div className="phone-rail-scrim" onClick={() => setPhoneOpen(false)} />
            <aside className={clsx(styles.rail, "phone-rail-panel")} data-testid="players-rail">
              <RailList
                tournament={tournament}
                className={styles.block}
                trailing={
                  <IconButton
                    size="small"
                    className={styles.foldButton}
                    aria-label={Messages.hidePlayers()}
                    data-testid="rail-fold"
                    onClick={() => setPhoneOpen(false)}
                  >
                    <KeyboardDoubleArrowRightRoundedIcon fontSize="small" />
                  </IconButton>
                }
              />
              {chatOn && !tournament && <GlobalChat />}
            </aside>
          </>
        )}
        <PhoneModsPopup />
      </>
    );
  }
  if (folded) {
    return (
      <>
        <FoldedRail onOpenFriends={() => openOn("friends")} onOpenChat={openChat} />
        <PhoneModsPopup />
      </>
    );
  }
  return (
    <>
      <aside className={styles.rail} style={{ width: OPEN_WIDTH }} data-testid="players-rail">
        <RailList
          tournament={tournament}
          className={styles.block}
          trailing={
            <Tooltip title={Messages.hidePlayers()} placement="top" disableInteractive={true}>
              <IconButton
                size="small"
                className={styles.foldButton}
                aria-label={Messages.hidePlayers()}
                data-testid="rail-fold"
                onClick={() => setChoice("folded")}
              >
                <KeyboardDoubleArrowRightRoundedIcon fontSize="small" />
              </IconButton>
            </Tooltip>
          }
        />
        {chatOn && !tournament && <GlobalChat />}
      </aside>
      <PhoneModsPopup />
    </>
  );
});

const RailList = ({
  tournament,
  ...props
}: {
  tournament?: string;
  className?: string;
  trailing: React.ReactElement;
}) => (tournament ? <TournamentRail code={tournament.toUpperCase()} {...props} /> : <OnlinePlayers {...props} />);

const FoldedRail = ({
  onOpenFriends,
  onOpenChat,
}: {
  onOpenFriends: () => void;
  /** Opens the rail with the global chat unfolded (none while the chat isn't there). */
  onOpenChat?: () => void;
}) => {
  const online = useSocial((s) => s.state.online);
  const conversations = useSocial((s) => s.state.conversations);
  const openTab = useSocial((s) => s.openTab);
  const friendUids = useFriendUids();
  const friendsOnline = useMemo(() => online.filter((p) => friendUids.has(p.uid)), [online, friendUids]);
  // Read once here for every picture (each read it on its own before).
  const streams = useTwitchStreams();
  const streaming = useMemo(() => new Set(streams.map((s) => s.uid)), [streams]);
  const unread = Object.values(conversations).reduce((n, c) => n + c.unread, 0);
  const chatUnread = useGlobalUnread();
  // Held sideways: no open button (Friends opens the rail), the friends a scrolling list with their names under their
  // pictures, and the Mods button at the bottom (the games list over the page).
  return (
    <aside className={clsx(styles.folded, "phone-rail")} data-testid="players-rail-folded">
      <Tooltip title={SocialMessages.friends()} placement="left">
        <IconButton
          size="small"
          className={styles.foldButton}
          aria-label={SocialMessages.friends()}
          data-testid="rail-open-friends"
          onClick={onOpenFriends}
        >
          <FriendsIcon fontSize="small" />
          {unread > 0 && <span className={styles.unread}>{unread}</span>}
        </IconButton>
      </Tooltip>
      {onOpenChat && (
        <Tooltip title={SocialMessages.globalChat()} placement="left">
          <IconButton
            size="small"
            className={styles.foldButton}
            aria-label={SocialMessages.globalChat()}
            data-testid="rail-open-chat"
            onClick={onOpenChat}
          >
            <ChatBubbleOutlineRoundedIcon fontSize="small" />
            {chatUnread > 0 && <span className={styles.unread}>{chatUnread}</span>}
          </IconButton>
        </Tooltip>
      )}
      <div className="phone-rail-friends" data-testid="rail-friends">
        {friendsOnline.map((p) => (
          <FriendPicture key={p.uid} player={p} live={streaming.has(p.uid)} onClick={() => openTab(p.uid, true)} />
        ))}
      </div>
      <ButtonBase
        className="phone-rail-mods"
        aria-label={PhoneMessages.mods()}
        data-testid="rail-open-mods"
        onClick={() => {
          setOfflineGamesShown(false);
          setGamesListOpen(true);
        }}
      >
        <FolderRoundedIcon />
        <span>{PhoneMessages.mods()}</span>
      </ButtonBase>
    </aside>
  );
};

/**
 * The rail's buttons in the chat bar on a phone, spread across it: friends, Mods (the Games page's games: their list
 * over the page shown; mods_popup.tsx) and the global chat. Friends and the chat open the panel over
 * the page, with their unread counts; conversations open from the friends list.
 */
const PhoneButtons = ({ onOpenFriends, onOpenChat }: { onOpenFriends: () => void; onOpenChat?: () => void }) => {
  const conversations = useSocial((s) => s.state.conversations);
  const unread = Object.values(conversations).reduce((n, c) => n + c.unread, 0);
  const chatUnread = useGlobalUnread();
  // The Games list open and games added (Android): Games, green, shows those to play offline; then Mods goes back.
  const listOpen = useGamesListOpen();
  const offlineShown = useOfflineGamesShown();
  const added = useOfflineGameCount();
  const gamesMode = listOpen && added > 0 && !offlineShown;
  const label = gamesMode ? PhoneMessages.games() : PhoneMessages.mods();
  return (
    <>
      <IconButton
        className="phone-dock-button"
        aria-label={SocialMessages.friends()}
        data-testid="rail-open-friends"
        onClick={onOpenFriends}
      >
        <FriendsIcon />
        {unread > 0 && <span className={styles.unread}>{unread}</span>}
      </IconButton>
      <ButtonBase
        className={clsx("phone-dock-mods", gamesMode && "phone-dock-games")}
        aria-label={label}
        data-testid="rail-open-mods"
        onClick={() => {
          if (gamesMode) {
            setOfflineGamesShown(true);
            return;
          }
          // Over the page it is on (mods_popup.tsx); a game picked there opens on the Games page.
          setOfflineGamesShown(false);
          setGamesListOpen(true);
        }}
      >
        <span className="phone-dock-mods-label">
          {gamesMode ? <SportsEsportsRoundedIcon /> : <FolderRoundedIcon />}
          {label}
        </span>
      </ButtonBase>
      {/* The global chat; before its stream is set up, the panel (its friends and conversations). */}
      <IconButton
        className="phone-dock-button"
        aria-label={SocialMessages.globalChat()}
        data-testid="rail-open-chat"
        onClick={onOpenChat ?? onOpenFriends}
      >
        <ChatBubbleOutlineRoundedIcon />
        {chatUnread > 0 && <span className={styles.unread}>{chatUnread}</span>}
      </IconButton>
    </>
  );
};

/** `live`: live on Twitch, the logo over the picture's top-right corner. The name is under the picture. */
const FriendPicture = ({ player, live, onClick }: { player: SocialPlayer; live: boolean; onClick: () => void }) => {
  const url = useMainPictureUrl(player.main, player.mainIcon);
  return (
    <Tooltip title={player.displayName} placement="left">
      <button
        type="button"
        className={clsx(styles.friend, "phone-rail-friend")}
        onClick={onClick}
        aria-label={player.displayName}
      >
        <span className="phone-rail-picture">
          <MainPicture url={url ?? null} size={20} />
          <span className={styles.onlineDot} />
          {live && <TwitchGlyph size={13} className={styles.twitchCorner} />}
        </span>
        <span className="phone-rail-name">{player.displayName}</span>
      </button>
    </Tooltip>
  );
};

export const PlayersRail = window.launcher?.bootstrap?.isAndroid === true ? PhonePlayersRail : UpstreamPlayersRail;
