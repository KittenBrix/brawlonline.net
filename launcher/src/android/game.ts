// game.ts - the parts of the desktop's DolphinManager and SettingsManager that the shared main-process modules run in
// the page use (ANDROID.md): the game is the app's (GameActivity, in its own process), so a playback (a spectated
// game, a replay) starts it with the comm file's path, as the desktop starts EmissaryRecomp with
// BRAWL_ONLINE_REPLAY_COMM; its status, spectator chat and list are the files beside the comm file, as there.
import type { ReplayCommunication, ReplayPlaybackStatus } from "../dolphin/types";
import { readFile, rename, unlink, writeFile, mkdir } from "./modules/fs";
import { callApp, ipcRenderer } from "./electron_shim";

type Paths = {
  data: string;
  online: string;
  launcher: string;
  replays: string;
  /** The phone's Project+ card (files/data/sd.raw) and its P+ release ("v3.2.1"). */
  card: string;
  pplusRelease: string;
};

export function appPaths(): Paths {
  return JSON.parse(window.AndroidLauncherBridge!.sendSync("android:paths", "null"));
}

// The answer is kept for a second: several timers ask while a game runs (game_settings, rooms, highlights, Project
// Punch), and each ask is a synchronous call into the app that holds up the page while the app asks Android. Starting
// or closing a game (electron_shim.ts appCall) and the app's game events forget it, so no answer outlives a change.
const RUNNING_TTL_MS = 1000;
let running: { value: boolean; at: number } | null = null;
export function forgetGameRunning(): void {
  running = null;
}
(globalThis as any).__androidGameStateChanged = forgetGameRunning;
ipcRenderer.on("dolphin_dolphinEvent", forgetGameRunning);

/** Whether the app's game (Dolphin or EmissaryRecomp) is running. */
export function gameRunning(): boolean {
  const now = Date.now();
  if (running && now - running.at < RUNNING_TTL_MS && now >= running.at) return running.value;
  const value = JSON.parse(window.AndroidLauncherBridge!.sendSync("android:gameRunning", "null")) === true;
  running = { value, at: now };
  return value;
}

let commPath: string | null = null;
let lastWriteMs = 0;
/** The seek bar's launcher side (setPlaybackOverlay), written beside each playback's comm file. */
let overlay: unknown = null;

async function writeJson(file: string, data: unknown): Promise<void> {
  if (data === null) {
    await unlink(file).catch(() => undefined);
    return;
  }
  const tmp = `${file}.launcher.tmp`;
  await writeFile(tmp, JSON.stringify(data));
  await rename(tmp, file);
}

async function writeComm(comm: ReplayCommunication): Promise<void> {
  // The core reads the comm file every 200 ms and acts on a new commandId (ReplayPlayback.cpp); as on the desktop, a
  // second write within a second of the last waits for it, except highlights (the next row, at once).
  if (comm.mode !== "highlights" && comm.mode !== "render") {
    const diff = Date.now() - lastWriteMs;
    if (diff < 1000) await new Promise((resolve) => setTimeout(resolve, 1000 - diff));
  }
  await writeJson(commPath!, comm);
  lastWriteMs = Date.now();
}

let beforePlayback: (() => Promise<void>) | null = null;

/** Run before a playback starts the game (game_settings.ts: the input display a replay shows). */
export function onBeforePlayback(run: () => Promise<void>): void {
  beforePlayback = run;
}

/** The playback (EmissaryRecomp's playback on the desktop): the app's game, playing what `comm` says. */
export const playback = {
  isOpen: () => commPath !== null && gameRunning(),
  /** The open (or last) playback's comm file: the highlight recorder follows its status (highlights.ts). */
  /** `dolphin`: in the app's Dolphin whatever Settings > Game picks (a render: highlights.ts). */
  async launch(comm: ReplayCommunication, dolphin = false): Promise<void> {
    if (this.isOpen()) {
      await writeComm(comm);
      return;
    }
    const dir = `${appPaths().launcher}/temp`;
    await mkdir(dir, { recursive: true });
    commPath = `${dir}/playback-comms-${Date.now().toString(16)}.json`;
    lastWriteMs = 0;
    await writeComm(comm);
    if (overlay) await writeJson(`${commPath}.overlay.json`, overlay);
    await beforePlayback?.().catch((err: unknown) => console.warn("[android] could not prepare the playback's settings", err));
    await callApp("android:playback", { comm: commPath, dolphin });
  },
  async setOverlay(next: unknown): Promise<void> {
    overlay = next;
    if (this.isOpen()) await writeJson(`${commPath}.overlay.json`, next);
  },
  close(): void {
    if (commPath && gameRunning()) void callApp("android:closeGame", {}).catch(() => undefined);
  },
  async status(): Promise<ReplayPlaybackStatus | null> {
    if (!commPath) return null;
    try {
      return JSON.parse(await readFile(`${commPath}.status.json`, "utf8"));
    } catch {
      return null;
    }
  },
  async writeSide(suffix: "chat" | "spectators" | "overlay", data: unknown): Promise<boolean> {
    if (!this.isOpen()) return false;
    await writeJson(`${commPath}.${suffix}.json`, data);
    return true;
  },
};

/** DolphinManager, as far as social and spectate ask (one playback, "playback"). */
export const gameManager = {
  netplayOnlineDir: () => appPaths().online,
  spectateDir: () => `${appPaths().data}/User/Spectate`,
  launchPlaybackDolphin: (_id: string, comm: ReplayCommunication) => playback.launch(comm),
  isPlaybackOpen: (_id?: string) => playback.isOpen(),
  closePlaybackDolphin: (_id?: string) => playback.close(),
  playbackStatus: (_id?: string) => playback.status(),
  writePlaybackChat: (_id: string, chat: unknown) => playback.writeSide("chat", chat),
  writePlaybackSpectators: (_id: string, list: unknown) => playback.writeSide("spectators", list),
};

/** SettingsManager, as far as they ask: the settings the app keeps (merged over the defaults by the shim). */
function settings(): any {
  return ipcRenderer.sendSync("getAppSettingsSync")?.settings ?? {};
}
export const settingsManager = {
  get: () => ipcRenderer.sendSync("getAppSettingsSync"),
  getDisableChat: (): boolean => !!settings().disableChat,
  getCloseDolphinAfterSpectating: (): boolean => settings().closeDolphinAfterSpectating !== false,
  getEnableMusic: (): boolean => settings().enableMusic !== false,
  onSettingChange(key: string, handler: (value: unknown) => void) {
    ipcRenderer.on("settings_settingChanged", (_e: unknown, payload: { updates?: { key: string; value: unknown }[] }) => {
      const update = payload?.updates?.find((u) => u.key === key);
      if (update) handler(update.value);
    });
  },
};
