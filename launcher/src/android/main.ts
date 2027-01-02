// main.ts - the desktop main-process modules the Android app runs in the page itself (ANDROID.md): their IPC
// handlers register with electron_shim's ipcMain, so the renderer's calls reach the same code as on desktop. What
// needs the phone itself (files, HTTP the accounts server allows only outside a browser, the game) goes to the app
// (EmissaryRecomp's LauncherBridge.java), which answers the endpoints that have no handler here.
import { PPLUS_ONLINE_GAME } from "@common/online_games";
import { mkdir, rename, writeFile } from "fs/promises";

import { gameOpenNow } from "@/lib/dolphin/use_dolphin_store";

import setupAccountsIpc from "../accounts/setup";
import { ipc_brawlbackGetState } from "../dolphin/brawlback/ipc";
import {
  ipc_cancelRoomLaunch,
  ipc_closeNetplayForSwitch,
  ipc_gameSwitchRequest,
  ipc_netplayFocused,
  ipc_prepareRoomLaunch,
  ipc_prepareSearchGames,
  ipc_setPlaybackOverlay,
} from "../dolphin/ipc";
import { clearRoomRequest, readGameStatus } from "../dolphin/room_handoff";
import { ipc_getGameStageIcons } from "../game_assets/ipc";
import { ipc_listSystemFonts, ipc_sendBugReport } from "../main/ipc";
import setupSocialIpc from "../social/setup";
import {
  ipc_multiviewDragEnd,
  ipc_multiviewDragStart,
  ipc_multiviewGetState,
  ipc_multiviewOpen,
} from "../spectate/ipc";
import setupSpectateIpc from "../spectate/setup";
import { setupControllerMode } from "./controller_mode";
import { callApp, unhandledEndpoints } from "./electron_shim";
import { appPaths, gameManager, gameRunning, playback, settingsManager } from "./game";
import { setupGamesTable } from "./games_table";
import { setupNoProfiles } from "./no_profiles";
import { requestRoom } from "./room_request";

const { accountsManager, serviceUrls, accountsClient } = setupAccountsIpc();

// The games table the desktop's Rust app gives since 0.2.57 (games_table.ts).
setupGamesTable(() => accountsClient.gamesTable(), appPaths().data);

setupControllerMode();

setupNoProfiles();

// Whether the player looks at the open game (match_alert.ts): on a phone the game is in front while it is open.
ipc_netplayFocused.main!.handle(async () => ({ focused: gameOpenNow(), searching: false }));

// Multiview (the desktop's window of several spectated games): not on a phone, its button hidden (spectate.tsx).
ipc_multiviewGetState.main!.handle(async () => ({ state: { open: false } }));
ipc_multiviewOpen.main!.handle(async () => {
  throw new Error("Multiview is on the desktop only.");
});
ipc_multiviewDragStart.main!.handle(async () => ({ open: false }));
ipc_multiviewDragEnd.main!.handle(async () => ({ cell: null }));

// Friends, chat and invites (social/setup.ts): the social stream through the app's fetch; the files the game's
// in-game chat shares (identity, hidden players) in its Online folder.
setupSocialIpc({
  accountsManager,
  accountsApi: serviceUrls.accountsApi,
  dolphinManager: gameManager as any,
});

// Spectating (spectate/setup.ts): the watch stream through the app's fetch, written to a live game file the app's
// game plays (game.ts's playback), with the spectator chat beside it.
setupSpectateIpc({
  accountsManager,
  accountsApi: serviceUrls.accountsApi,
  dolphinManager: gameManager as any,
  settingsManager: settingsManager as any,
});

// A room or queue for the game about to start (dolphin/room_handoff.ts): the game's core reads it from its
// Online folder, as the desktop's Dolphin and EmissaryRecomp do.
ipc_prepareRoomLaunch.main!.handle(async ({ code, ruleset, visibility }) => {
  const req = await requestRoom(appPaths().online, code, ruleset, visibility);
  return { id: req.id };
});
ipc_cancelRoomLaunch.main!.handle(async ({ id }) => {
  await clearRoomRequest(appPaths().online, id);
  return { success: true };
});

// Bug reports: the desktop's (AccountsManager.sendBugReport), with the phone's logs zipped by the app.
ipc_sendBugReport.main!.handle(async ({ uid, description }) => {
  const info = await callApp("android:systemInfo", {});
  // What the phone's launcher asked the app for and it has no handler for yet (electron_shim's unhandledEndpoints):
  // the screens that don't work on Android, in the report itself.
  const missing = unhandledEndpoints();
  const req = {
    description: missing.length
      ? `${description}\n\n[Android] missing endpoints this run: ${missing
          .map((m) => `${m.name} x${m.count}`)
          .join(", ")}`
      : description,
    launcherVersion: `${info.appVersion} (Android)`,
    platform: info.platform,
  };
  return await accountsManager.sendBugReport(uid, req, async () => {
    const { zipBase64 } = await callApp("android:logsZip", {});
    return Uint8Array.from(atob(zipBase64), (c) => c.charCodeAt(0)) as Uint8Array<ArrayBuffer>;
  });
});

// The built-in games' store (Settings > Mod Versions, the game chips) and the mods of Project+ that play online
// (the logo's game menu): games.ts, mods.ts.
import "./games";
import "./mods";

// Other Games rooms (the Games page's Create room and Join) in the app's Dolphin.
import { setupRooms } from "./rooms";
setupRooms(accountsManager);
// Project Punch (Settings > Add-ons): project_punch.ts.
import "./project_punch";

// The playback's seek bar colours and toasts (dolphin/ipc.ts setPlaybackOverlay).
ipc_setPlaybackOverlay.main!.handle(async ({ overlay }) => {
  await playback.setOverlay(overlay);
  return { success: true };
});

// A search of several games whose match is in a game the running one could not switch to by itself
// (DolphinManager.gameSwitchRequest, docs/design/game-switch.md §4.3): game-status.json's `switchTo`. Project+ is the
// one game the app plays so far; a mod's id comes with mods on Android.
ipc_gameSwitchRequest.main!.handle(async () => {
  if (!gameRunning()) {
    return { request: null };
  }
  const read = await readGameStatus(appPaths().online);
  if (read.kind !== "fresh") {
    return { request: null };
  }
  const s = (
    read.status as {
      switchTo?: { game?: unknown; mode?: unknown; at?: unknown };
    }
  ).switchTo;
  if (!s || typeof s.game !== "string" || typeof s.at !== "string" || !s.game.startsWith("Project+:")) {
    return { request: null };
  }
  return {
    request: {
      gameId: PPLUS_ONLINE_GAME,
      mode: s.mode === "ranked" ? "ranked" : "unranked",
      at: s.at,
    },
  };
});
// The games a search plays (DolphinManager.prepareSearchGames: search-games.json, which the game reads for every
// search). Project+ is the one game here so far, so the list is "this game only", as the desktop's for a search of
// one game.
ipc_prepareSearchGames.main!.handle(async () => {
  const dir = appPaths().online;
  await mkdir(dir, { recursive: true });
  await writeFile(`${dir}/search-games.json.tmp`, JSON.stringify({ version: 1, games: [], onlyThis: false }));
  await rename(`${dir}/search-games.json.tmp`, `${dir}/search-games.json`);
  return { names: [] };
});

// Brawlback is a desktop Dolphin: not on a phone (Settings hides it; Home asks for its state).
ipc_brawlbackGetState.main!.handle(async () => ({
  status: "unsupported",
  folder: "",
  account: null,
  dolphin: { installed: null, latest: null },
  cardReady: false,
  cardBytes: 0,
  disc: { status: "none", md5: null },
  job: null,
  enabled: false,
  connection: "off",
  online: null,
  queue: "idle",
  match: null,
  rooms: null,
  room: null,
  error: null,
}));

// Closes the game for that switch.
ipc_closeNetplayForSwitch.main!.handle(async () => {
  await callApp("android:closeGame", {});
  return { success: true };
});

// A mod's stage icons (game_assets' GameStageIcons, from its card): none until mods are on Android, so the stage
// pickers show the names, as the desktop does when a card cannot be read.
ipc_getGameStageIcons.main!.handle(async () => ({ stages: null }));
// The theme picker's Pick Your Own list: a WebView cannot read the phone's installed fonts by name, so none (the picker
// shows an empty list, as on a desktop where reading them failed; font_picker.tsx).
ipc_listSystemFonts.main!.handle(async () => ({ families: [] }));

// The Replays tab (replays.ts).
import "./replays";
// Replays > Highlights, and a replay's (highlights.ts).
import "./highlights";

// The settings the game reads (input delay, music, chat, replays...), in its Dolphin.ini.
import { setupGameSettings } from "./game_settings";

setupGameSettings();
