// game_settings.ts - the launcher's settings the game reads (ANDROID.md), as the desktop's settings subscriptions
// (settings/setup.ts) give them to the netplay game: its Dolphin.ini's [Online] section (dolphin/config/config.ts's
// setOnlineSettings), written as the launcher starts, as it comes back to the front, and on each change; and the
// request files in the Online folder that a running game (Dolphin or EmissaryRecomp, one core) takes within a second.
// Android's Dolphin and EmissaryRecomp share the one Dolphin.ini and Online folder.
import { currentClipButtons } from "@common/clip_hotkey";
import {
  INPUT_DELAY_NORMAL,
  INPUT_DELAY_SMOOTH,
  inputDelayForGame,
  normalizeInputDelay,
  offlineDelayFrames,
} from "@common/input_delay";
import type { InputDisplaySettings } from "@common/input_display";
import { INPUT_DISPLAY_REQUEST_FILE, inputDisplayInReplays, normalizeInputDisplay } from "@common/input_display";
import { DOLPHIN_INI_SECTION } from "@common/product";
import { normalizeQuickChat, QUICK_CHAT_FILE, quickChatFileText } from "@common/quick_chat";

import { setOnlineSettings } from "../dolphin/config/config";
import { IniFile } from "../dolphin/config/ini_file";
import { configInterpolates } from "../dolphin/emissary/launch";
import { writeInputDelayRequest } from "../dolphin/input_delay_handoff";
import { onlineDelayOf } from "../dolphin/last_online_delay";
import { readGameStatus } from "../dolphin/room_handoff";
import { ipcRenderer } from "./electron_shim";
import { appPaths, gameRunning, onBeforePlayback, playback } from "./game";
import { mkdir, readFile, rename, writeFile } from "./modules/fs";

type Settings = Record<string, any>;
type Update = { key: string; value: unknown };

function settings(): Settings {
  return ipcRenderer.sendSync("getAppSettingsSync")?.settings ?? {};
}

/**
 * EmissaryRecomp plays and its Config.toml interpolates above 60 FPS (emissary/launch.ts `configInterpolates`): Match
 * Offline plays a frame less there, as on the desktop.
 */
async function interpolates(s: Settings): Promise<boolean> {
  if (s.playProjectPlusWith !== "emissary") return false;
  try {
    return configInterpolates(await readFile(`${appPaths().data}/Config.toml`, "utf8"));
  } catch {
    return false;
  }
}

/**
 * The profile a phone plays for the setting: Normal as Smooth. The profiles are tuned to a PC's cost of re-running a
 * frame in a rollback (GameplaySession.h ProfileInputDelay: median 3.3 ms, so Normal leaves rollbacks 1-2 frames
 * deep). A phone re-runs a frame in 8-12 ms (EmissaryRecomp docs/android.md, Pixel 7), so each such rollback costs it
 * 2-3 frames and the match slows: Smooth's one frame more (never past the delay that leaves no rollbacks) keeps them
 * shallow. A player's delay smooths only their own screen. Aggressive and a number of frames stay as picked.
 */
export function phoneInputDelay(setting: number): number {
  return setting === INPUT_DELAY_NORMAL ? INPUT_DELAY_SMOOTH : setting;
}

/** The input delay and offline frames as the game takes them (SettingsManager's getGameInputDelay and getOfflineDelayFrames). */
async function inputDelays(s: Settings): Promise<{ inputDelay: number; offlineInputDelay: number }> {
  const interp = await interpolates(s);
  const setting = phoneInputDelay(normalizeInputDelay(s.inputDelay));
  return {
    inputDelay: inputDelayForGame(setting, interp),
    offlineInputDelay: offlineDelayFrames(setting, s.offlineInputDelay ?? true, s.lastOnlineInputDelay ?? null, interp),
  };
}

/**
 * The input display as the game takes it: a game played as Settings > Game > Input Display's switch, a replay or a
 * spectated game as its Show in replays (not set: as the switch). The desktop's netplay and playback Dolphins each
 * have their own Dolphin.ini; the phone's one game has one, so a playback is given its own just before it starts
 * (onBeforePlayback), and writeAll gives a game the switch's again when the app comes back to the front.
 */
function inputDisplayFor(s: Settings, replays: boolean): InputDisplaySettings {
  const d = normalizeInputDisplay(s.inputDisplay);
  const { replays: _, ...rest } = d;
  return { ...rest, enabled: replays ? inputDisplayInReplays(d) : d.enabled };
}

/**
 * Settings > Game > Ranked Opponent ("full", "nameOnly", "blind") as the game reads it (`[Online] RankedOpponent` and
 * rank-display.json's "opponent"; the desktop's ranked_opponent_ini): anything else is Full.
 */
function rankedOpponentIni(value: unknown): string {
  return value === "nameOnly" ? "NameOnly" : value === "blind" ? "Blind" : "Full";
}

/** Every [Online] option the desktop's netplay Dolphin gets, from the settings now. */
async function allOptions(s: Settings): Promise<Record<string, unknown>> {
  return {
    replayPath: s.rootSlpPath,
    enableNetplayReplays: s.enableNetplayReplays,
    enableMonthlySubfolders: s.useMonthlySubfolders,
    ...(await inputDelays(s)),
    matchMobile: s.matchMobile ?? true,
    enableMusic: s.enableMusic,
    disableChat: s.disableChat,
    potatoMode: s.potatoMode,
    disableScreenShake: s.disableScreenShake,
    redFlashLCancel: s.redFlashLCancel,
    inputDisplay: inputDisplayFor(s, playback.isOpen()),
    rankedOpponent: rankedOpponentIni(s.rankedOpponent),
    clipHotkey: s.clipOnLrz ? currentClipButtons(s.clipHotkeys) : 0,
    showRank: s.enableRankDisplay,
    enableStreamGames: s.enableStreamGames,
    netplayNetwork: s.netplayNetwork,
  };
}

async function writeIni(options: Record<string, unknown>): Promise<void> {
  const defined = Object.fromEntries(Object.entries(options).filter(([, v]) => v !== undefined));
  if (Object.keys(defined).length === 0) return;
  const { rankedOpponent, ...synced } = defined;
  await IniFile.modify(`${appPaths().data}/User/Config/Dolphin.ini`, (ini) => {
    // (setOnlineSettings, the desktop's TypeScript one, predates it; it saves the file.)
    if (typeof rankedOpponent === "string") ini.getOrCreateSection(DOLPHIN_INI_SECTION).set("RankedOpponent", rankedOpponent);
    return setOnlineSettings(ini, synced as any);
  });
}

/** A request file in the Online folder, written whole (a reader never sees half of it). */
async function writeOnline(name: string, data: unknown): Promise<void> {
  const dir = appPaths().online;
  await mkdir(dir, { recursive: true });
  const file = `${dir}/${name}`;
  const tmp = `${file}.${Date.now().toString(16)}${Math.random().toString(16).slice(2)}.tmp`;
  await writeFile(tmp, typeof data === "string" ? data : JSON.stringify(data));
  await rename(tmp, file);
}

async function writeQuickChat(s: Settings): Promise<void> {
  await writeOnline(QUICK_CHAT_FILE, quickChatFileText(normalizeQuickChat(s.quickChat)));
}

/** What the desktop's settings/setup.ts does for each changed setting, for the one game. */
async function onChanged(keys: Set<string>): Promise<void> {
  const s = settings();
  const running = gameRunning();
  const options = await allOptions(s);
  const pick = (...names: string[]) => Object.fromEntries(names.map((n) => [n, options[n]]));
  const simple: Record<string, string> = {
    rootSlpPath: "replayPath",
    enableNetplayReplays: "enableNetplayReplays",
    useMonthlySubfolders: "enableMonthlySubfolders",
    enableMusic: "enableMusic",
    potatoMode: "potatoMode",
    disableScreenShake: "disableScreenShake",
    redFlashLCancel: "redFlashLCancel",
    enableStreamGames: "enableStreamGames",
    netplayNetwork: "netplayNetwork",
  };
  const ini: Record<string, unknown> = {};
  for (const key of keys) if (simple[key]) ini[simple[key]] = options[simple[key]];

  if (keys.has("inputDelay") || keys.has("playProjectPlusWith")) {
    Object.assign(ini, pick("inputDelay", "offlineInputDelay"));
    // A running game changes it at once, mid-game too.
    if (running && keys.has("inputDelay")) {
      await writeInputDelayRequest(appPaths().online, {
        inputDelay: options.inputDelay as number,
        offlineDelay: options.offlineInputDelay as number,
      });
    }
  } else if (keys.has("offlineInputDelay") || keys.has("lastOnlineInputDelay")) {
    // Only the offline frames: never the online delay of a game running.
    Object.assign(ini, pick("offlineInputDelay"));
    if (running) await writeInputDelayRequest(appPaths().online, { offlineDelay: options.offlineInputDelay as number });
  }
  if (keys.has("matchMobile")) {
    Object.assign(ini, pick("matchMobile"));
    await writeOnline("matchmaking-settings.json", { version: 1, matchMobile: options.matchMobile });
  }
  if (keys.has("inputDisplay")) {
    Object.assign(ini, pick("inputDisplay"));
    if (running) await writeOnline(INPUT_DISPLAY_REQUEST_FILE, { version: 1, ...(options.inputDisplay as object) });
  }
  if (keys.has("clipOnLrz") || keys.has("clipHotkeys")) {
    Object.assign(ini, pick("clipHotkey"));
    if (running) await writeOnline("clip-hotkey.json", { version: 1, buttons: options.clipHotkey });
  }
  if (keys.has("disableChat")) {
    Object.assign(ini, pick("disableChat"));
    await writeOnline("chat-settings.json", { version: 1, disabled: options.disableChat });
  }
  if (keys.has("enableRankDisplay")) {
    Object.assign(ini, pick("showRank"));
    if (running) await writeOnline("rank-display.json", { version: 1, shown: options.showRank });
  }
  if (keys.has("rankedOpponent")) {
    // The next Ranked match's; a running game takes it within a second (the desktop's sendRankedOpponentToGame).
    Object.assign(ini, pick("rankedOpponent"));
    if (running) await writeOnline("rank-display.json", { version: 1, opponent: options.rankedOpponent });
  }
  if (keys.has("quickChat")) await writeQuickChat(s);
  await writeIni(ini);
}

/** Everything, as the desktop has it before each game starts. */
async function writeAll(): Promise<void> {
  const s = settings();
  await writeIni(await allOptions(s));
  await writeQuickChat(s);
}

/**
 * The delay of the last online game (dolphin/last_online_delay.ts): what offline play matches on Automatic. While the
 * game runs, its game-status.json says the running game's delay; each new one is kept.
 */
function watchLastOnlineDelay(): void {
  let busy = false;
  setInterval(() => {
    if (busy || !gameRunning()) return;
    busy = true;
    void (async () => {
      const read = await readGameStatus(appPaths().online);
      const delay = read.kind === "fresh" ? onlineDelayOf(read.status) : null;
      if (delay !== null && delay !== settings().lastOnlineInputDelay) {
        await window.launcher.settings.updateSettings([{ key: "lastOnlineInputDelay", value: delay }]);
      }
    })()
      .catch((err) => console.warn("[android] could not read the online game's delay", err))
      .finally(() => {
        busy = false;
      });
  }, 5_000);
}

const warn = (what: string) => (err: unknown) => console.warn(`[android] could not ${what}`, err);

export function setupGameSettings(): void {
  void writeAll().catch(warn("write the game's settings"));
  // A replay or a spectated game: the input display as Show in replays has it.
  onBeforePlayback(async () => {
    await writeIni({ inputDisplay: inputDisplayFor(settings(), true) });
  });
  ipcRenderer.on("settings_settingChanged", (_e: unknown, payload: { updates?: Update[] }) => {
    const keys = new Set((payload?.updates ?? []).map((u) => u.key));
    if (keys.size > 0) void onChanged(keys).catch(warn("give the game its changed settings"));
  });
  // Back from the game: its Config.toml (interpolation) may have changed in its own settings.
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible") void writeAll().catch(warn("write the game's settings"));
  });
  watchLastOnlineDelay();
}
