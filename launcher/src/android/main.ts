// main.ts - the desktop main-process modules the Android app runs in the page itself (ANDROID.md): their IPC
// handlers register with electron_shim's ipcMain, so the renderer's calls reach the same code as on desktop. What
// needs the phone itself (files, HTTP the accounts server allows only outside a browser, the game) goes to the app
// (EmissaryRecomp's LauncherBridge.java), which answers the endpoints that have no handler here.
import { mkdir } from "fs/promises";

import setupAccountsIpc from "../accounts/setup";
import { ipc_gamesOpenFolder } from "../dolphin/games/ipc";
import { PPLUS_ONLINE_GAME } from "@common/online_games";

import {
  ipc_cancelRoomLaunch,
  ipc_closeNetplayForSwitch,
  ipc_gameSwitchRequest,
  ipc_prepareRoomLaunch,
  ipc_setPlaybackOverlay,
} from "../dolphin/ipc";
import { clearRoomRequest, readGameStatus, writeRoomRequest } from "../dolphin/room_handoff";
import { ipc_getGameStageIcons } from "../game_assets/ipc";
import { ipc_sendBugReport } from "../main/ipc";
import setupSocialIpc from "../social/setup";
import setupSpectateIpc from "../spectate/setup";
import { callApp, shell } from "./electron_shim";
import { appPaths, gameManager, playback, settingsManager } from "./game";

const { accountsManager, serviceUrls } = setupAccountsIpc();

// Friends, chat and invites (social/setup.ts): the social stream through the app's fetch; the files the game's
// in-game chat shares (identity, hidden players) in its Online folder.
setupSocialIpc({ accountsManager, accountsApi: serviceUrls.accountsApi, dolphinManager: gameManager as any });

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
ipc_prepareRoomLaunch.main!.handle(async ({ code, ruleset, isPrivate }) => {
  const req = await writeRoomRequest(appPaths().online, code, new Date(), ruleset, isPrivate);
  return { id: req.id };
});
ipc_cancelRoomLaunch.main!.handle(async ({ id }) => {
  await clearRoomRequest(appPaths().online, id);
  return { success: true };
});

// Bug reports: the desktop's (AccountsManager.sendBugReport), with the phone's logs zipped by the app.
ipc_sendBugReport.main!.handle(async ({ uid, description }) => {
  const info = await callApp("android:systemInfo", {});
  const req = { description, launcherVersion: `${info.appVersion} (Android)`, platform: info.platform };
  return await accountsManager.sendBugReport(uid, req, async () => {
    const { zipBase64 } = await callApp("android:logsZip", {});
    return Uint8Array.from(atob(zipBase64), (c) => c.charCodeAt(0)) as Uint8Array<ArrayBuffer>;
  });
});

// A game's folder, or with no id the folder of every game's files (Settings > Game's "Open Card Folder"): the app
// shows its files in the phone's Files app (AppFilesProvider.java), where an old card is deleted by hand.
// dolphin/games/games.ts GAMES_FOLDER (that module is not in this bundle yet).
const GAMES_FOLDER = "games";
ipc_gamesOpenFolder.main!.handle(async ({ id }) => {
  if (id !== "" && !/^[a-z0-9][a-z0-9-]*$/.test(id)) throw new Error("Not a game.");
  const folder = id === "" ? `${appPaths().data}/${GAMES_FOLDER}` : `${appPaths().data}/${GAMES_FOLDER}/${id}`;
  await mkdir(folder, { recursive: true });
  await shell.openPath(folder);
  return { success: true };
});

// The playback's seek bar colours and toasts (dolphin/ipc.ts setPlaybackOverlay).
ipc_setPlaybackOverlay.main!.handle(async ({ overlay }) => {
  await playback.setOverlay(overlay);
  return { success: true };
});

// A search of several games whose match is in a game the running one could not switch to by itself
// (DolphinManager.gameSwitchRequest, docs/design/game-switch.md §4.3): game-status.json's `switchTo`. Project+ is the
// one game the app plays so far; a mod's id comes with mods on Android.
ipc_gameSwitchRequest.main!.handle(async () => {
  if (!JSON.parse(window.AndroidLauncherBridge!.sendSync("android:gameRunning", "null"))) return { request: null };
  const read = await readGameStatus(appPaths().online);
  if (read.kind !== "fresh") return { request: null };
  const s = (read.status as { switchTo?: { game?: unknown; mode?: unknown; at?: unknown } }).switchTo;
  if (!s || typeof s.game !== "string" || typeof s.at !== "string" || !s.game.startsWith("Project+:")) {
    return { request: null };
  }
  return { request: { gameId: PPLUS_ONLINE_GAME, mode: s.mode === "ranked" ? "ranked" : "unranked", at: s.at } };
});
// Closes the game for that switch.
ipc_closeNetplayForSwitch.main!.handle(async () => {
  await callApp("android:closeGame", {});
  return { success: true };
});

// A mod's stage icons (game_assets' GameStageIcons, from its card): none until mods are on Android, so the stage
// pickers show the names, as the desktop does when a card cannot be read.
ipc_getGameStageIcons.main!.handle(async () => ({ stages: null }));

// The Replays tab (replays.ts).
import "./replays";
// Replays > Highlights, and a replay's (highlights.ts).
import "./highlights";

// The settings the game reads (input delay, music, chat, replays...), in its Dolphin.ini.
import { setupGameSettings } from "./game_settings";

setupGameSettings();
