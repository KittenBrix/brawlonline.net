// notifications_menu.tsx - the bell's menu on a phone (Android test build): what came in, one row per player.
//
// The desktop's bell turns the notification sounds on and off. On a phone it opens this menu instead: at the top a
// switch for notifications (phone notifications and staying online in the background, android_alerts.ts; the sounds
// follow it), then a row per player with something waiting, newest first: a friend request (Accept / Decline), an
// invite (Yes / No, as its pop-up), or unread messages (the newest line; a tap opens the chat). Requests stay on the
// server, so they are here after the app was closed; messages are the ones that came while the app was running (a DM
// to a player who is offline isn't delivered: the server answers the sender "offline").
import NotificationsOffOutlinedIcon from "@mui/icons-material/NotificationsOffOutlined";
import NotificationsOutlinedIcon from "@mui/icons-material/NotificationsOutlined";
import Badge from "@mui/material/Badge";
import IconButton from "@mui/material/IconButton";
import Popover from "@mui/material/Popover";
import Switch from "@mui/material/Switch";
import Tooltip from "@mui/material/Tooltip";
import type { Conversation, Friend, Invite } from "@social/types";
import { useMemo, useState } from "react";

import { useNotificationSounds } from "@/lib/hooks/use_settings";
import { androidAlertsOn, setAndroidAlerts } from "@/lib/social/android_alerts";
import { useSocial } from "@/lib/social/use_social";

import { InviteCard, RequestCard } from "./invite_notifications";
import styles from "./social.module.css";

type Row =
  | { kind: "request"; uid: string; at: number; player: Friend }
  | { kind: "invite"; uid: string; at: number; invite: Invite }
  | { kind: "message"; uid: string; at: number; conversation: Conversation };

/** One row per player: a request first, then an invite, then their messages; the newest first. */
function useRows(): Row[] {
  const state = useSocial((s) => s.state);
  return useMemo(() => {
    const byUid = new Map<string, Row>();
    const ignored = new Set(state.ignored);
    for (const player of state.friends.incoming) {
      if (!ignored.has(player.uid)) {
        byUid.set(player.uid, { kind: "request", uid: player.uid, at: Date.parse(player.since ?? "") || 0, player });
      }
    }
    for (const invite of state.invites) {
      if (!byUid.has(invite.from.uid)) {
        byUid.set(invite.from.uid, { kind: "invite", uid: invite.from.uid, at: invite.receivedAt, invite });
      }
    }
    for (const [uid, conversation] of Object.entries(state.conversations)) {
      if (conversation.unread > 0 && !byUid.has(uid) && !ignored.has(uid)) {
        const last = conversation.lines.filter((l) => !l.own).slice(-1)[0];
        byUid.set(uid, { kind: "message", uid, at: last?.at ?? 0, conversation });
      }
    }
    return [...byUid.values()].sort((a, b) => b.at - a.at);
  }, [state]);
}

const MessageRow = ({ conversation, onOpen }: { conversation: Conversation; onOpen: () => void }) => {
  const last = conversation.lines.filter((l) => !l.own).slice(-1)[0];
  return (
    <button
      type="button"
      className={styles.invite}
      style={{ textAlign: "left", width: "100%", cursor: "pointer", font: "inherit" }}
      onClick={onOpen}
      data-testid={`notification-message-${conversation.player.uid}`}
    >
      <div style={{ display: "flex", justifyContent: "space-between", gap: 8 }}>
        <strong>{conversation.player.displayName}</strong>
        <span style={{ opacity: 0.7 }}>
          {conversation.unread === 1 ? "1 new message" : `${conversation.unread} new messages`}
        </span>
      </div>
      {last && (
        <div
          className={styles.inviteDetail}
          style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}
        >
          {last.text}
        </div>
      )}
    </button>
  );
};

/** The bell in the sidebar on a phone: a badge with the rows' count, a tap opens the menu. */
export const NotificationsBell = ({ placement }: { placement?: "right" }) => {
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  const [on, setOn] = useState(androidAlertsOn);
  const [, setSounds] = useNotificationSounds();
  const rows = useRows();
  const openTab = useSocial((s) => s.openTab);

  const toggle = (next: boolean) => {
    setOn(next);
    setAndroidAlerts(next);
    void setSounds(next);
  };

  return (
    <>
      <Tooltip title="Notifications" placement={placement}>
        <IconButton aria-label="Notifications" onClick={(e) => setAnchor(e.currentTarget)}>
          <Badge badgeContent={rows.length} color="error" max={99}>
            {on ? <NotificationsOutlinedIcon /> : <NotificationsOffOutlinedIcon />}
          </Badge>
        </IconButton>
      </Tooltip>
      <Popover
        open={anchor !== null}
        anchorEl={anchor}
        onClose={() => setAnchor(null)}
        anchorOrigin={{ vertical: "bottom", horizontal: "right" }}
        transformOrigin={{ vertical: "bottom", horizontal: "left" }}
        slotProps={{ paper: { style: { width: 320, maxHeight: "80vh", display: "flex", flexDirection: "column" } } }}
      >
        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            padding: "8px 12px",
            borderBottom: "1px solid rgb(255 255 255 / 10%)",
          }}
        >
          <div>
            <div style={{ fontWeight: 600 }}>Notifications</div>
            <div style={{ fontSize: 11, opacity: 0.7 }}>
              {on ? "On: you stay online while the app is in the background" : "Off"}
            </div>
          </div>
          <Switch
            checked={on}
            onChange={(e) => toggle(e.target.checked)}
            inputProps={{ "aria-label": "Notifications on or off" }}
          />
        </div>
        <div style={{ overflowY: "auto", padding: 8, display: "flex", flexDirection: "column", gap: 8 }}>
          {rows.length === 0 && (
            <div style={{ padding: 16, textAlign: "center", opacity: 0.7, fontSize: 13 }}>Nothing new</div>
          )}
          {rows.map((row) =>
            row.kind === "request" ? (
              <RequestCard key={row.uid} player={row.player} />
            ) : row.kind === "invite" ? (
              <InviteCard key={row.uid} invite={row.invite} />
            ) : (
              <MessageRow
                key={row.uid}
                conversation={row.conversation}
                onOpen={() => {
                  openTab(row.uid, true, row.conversation.player);
                  setAnchor(null);
                }}
              />
            ),
          )}
        </div>
      </Popover>
    </>
  );
};
