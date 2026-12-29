// ipc.ts - Settings > Game client's channels in the Tauri mobile apps (docs/mobile-backends.md, section 7). Fork-only: the
// handlers are src-tauri/app/src/mobile/engine_ipc.rs over crates/engine_seam/src/settings.rs, whose structs these types copy.
import type { EmptyPayload } from "utils/ipc";
import { _, makeEndpoint } from "utils/ipc";

/** A game client (Emissary, Dragoon, Dolphin), usable on this device or not. */
export type EngineClient = {
  id: string;
  name: string;
  usable: boolean;
  /** Why not, when it isn't. */
  reason: string | null;
  installed: number;
  /** The client that plays. */
  selected: boolean;
};

export type EngineVersion = {
  backend: string;
  version: string;
  core: string;
  selected: boolean;
  pinned: boolean;
  preview: boolean;
  /** Matchmaking takes no game of this version. */
  offlineOnly: boolean;
  usable: boolean;
  reason: string | null;
  /** The player added it from a file or folder. */
  sideloaded: boolean;
};

/** A version to download: not installed, or installed as an older build or as one the player added. */
export type EngineOffer = {
  backend: string;
  version: string;
  core: string;
  preview: boolean;
  offlineOnly: boolean;
  /** Of the download. */
  bytes: number;
};

/** The download under way. */
export type EngineDownload = {
  backend: string;
  version: string;
  done: number;
  total: number;
  /** "installing" can't be stopped. */
  phase: "downloading" | "installing";
};

export type EnginesState = {
  clients: EngineClient[];
  versions: EngineVersion[];
  offers: EngineOffer[];
  /** One version is built into the app, so there is nothing to choose between (iOS). */
  linked: boolean;
  /** Nothing can be changed under a game. */
  gameRunning: boolean;
  /** The versions can't be read yet: the app is starting. */
  ready: boolean;
};

/**
 * What a change answered: the new state either way, and why it was refused (nothing when the player stopped it). With
 * `ok`, a message is something to tell besides.
 */
export type EnginesOutcome = {
  ok: boolean;
  message: string | null;
  state: EnginesState;
};

/** A version; without one, `engines:select` takes the client's newest that can be used. */
export type EnginePick = { backend: string; version?: string };

/** `replace`: also a version the player added themselves, who agreed. */
export type EngineInstall = { backend: string; version: string; replace: boolean };

export const ipc_enginesList = makeEndpoint.main("engines:list", <EmptyPayload>_, <EnginesState>_);
export const ipc_enginesSelect = makeEndpoint.main("engines:select", <EnginePick>_, <EnginesOutcome>_);
/** Installs a preview (a prerelease the store offers) and plays it. */
export const ipc_enginesPreview = makeEndpoint.main("engines:preview", <EnginePick>_, <EnginesOutcome>_);
export const ipc_enginesLeavePreview = makeEndpoint.main("engines:leavePreview", <EmptyPayload>_, <EnginesOutcome>_);
/** An older version, installed first if it is only offered; it is pinned. */
export const ipc_enginesRevert = makeEndpoint.main("engines:revert", <EnginePick>_, <EnginesOutcome>_);
export const ipc_enginesPin = makeEndpoint.main("engines:pin", <EnginePick>_, <EnginesOutcome>_);
export const ipc_enginesUnpin = makeEndpoint.main("engines:unpin", <EnginePick>_, <EnginesOutcome>_);
/** Downloads an offered version. An update of the one in use plays from then on; the others wait to be selected. */
export const ipc_enginesInstall = makeEndpoint.main("engines:install", <EngineInstall>_, <EnginesOutcome>_);
/** Looks again which versions may be had. */
export const ipc_enginesRefresh = makeEndpoint.main("engines:refresh", <EmptyPayload>_, <EnginesOutcome>_);
export const ipc_enginesProgress = makeEndpoint.main(
  "engines:progress",
  <EmptyPayload>_,
  <{ download: EngineDownload | null }>_,
);
export const ipc_enginesCancel = makeEndpoint.main("engines:cancel", <EmptyPayload>_, <EmptyPayload>_);
/**
 * Android: looks for a newer release of the app itself. `found`: the app asks the player about it, over the page.
 * `message`: why it could not be looked for.
 */
export const ipc_checkAppUpdate = makeEndpoint.main(
  "engines:checkAppUpdate",
  <EmptyPayload>_,
  <{ found: boolean; message: string | null }>_,
);
/** Android: a phone notification, unless the app is on the screen (src-tauri/app/src/mobile/android/phone.rs). */
export type PhoneAlert = { channel: "chat" | "invites" | "match"; title: string; body: string; tag: string };
export const ipc_phoneNotify = makeEndpoint.main("engines:notify", <PhoneAlert>_, <EmptyPayload>_);
/** Android 13 and later asks the player whether the app may notify, once. */
export const ipc_phoneNotifyPermission = makeEndpoint.main(
  "engines:notifyPermission",
  <EmptyPayload>_,
  <EmptyPayload>_,
);
/** Whether the app stays online in the background, and notifies. */
export const ipc_phoneKeepOnline = makeEndpoint.main("engines:keepOnline", <{ on: boolean }>_, <EmptyPayload>_);
/** On Wi-Fi that isn't paid for by the megabyte. */
export const ipc_phoneOnWifi = makeEndpoint.main("engines:onWifi", <EmptyPayload>_, <{ wifi: boolean }>_);
/** Asks for a pack of the player's own with the system's picker, a zip or its unpacked folder, and installs it. */
export const ipc_enginesSideload = makeEndpoint.main("engines:sideload", <{ folder: boolean }>_, <EnginesOutcome>_);

/** What can be brought over from the old Android app (src-tauri/app/src/mobile/android/import_old.rs `Kind`). */
export type OldAppPart = "replays" | "textures" | "settings" | "signIn" | "skins" | "stages" | "music" | "disc";

export type OldAppState = {
  installed: boolean;
  /** No account, replay, skin, stage or song is here yet. */
  fresh: boolean;
  /** A sign-in of the old app joins this app's at its next start. */
  waiting: boolean;
};

export type OldAppFolder = {
  /** Without a message: the player closed the picker. */
  ok: boolean;
  message: string | null;
  /** What is in the folder: how many (files, or sign-ins) and their bytes. */
  parts: { id: OldAppPart; count: number; bytes: number }[];
  /** The old launcher's own folder is in it: its settings, sign-ins, skins, stages and music. */
  launcher: boolean;
  /** Free on this device, when it tells. */
  free: number | null;
};

export type OldAppResult = {
  /** Without a message: the player stopped it. */
  ok: boolean;
  message: string | null;
  /** `done` came over, `kept` were here already, `failed` did not come. */
  parts: { id: OldAppPart; done: number; kept: number; failed: number; message: string | null }[];
  /** A sign-in is here once the app was started again. */
  restart: boolean;
};

/** Android: the data of the old app, which the player picks the folder of (import_ipc.rs). */
export const ipc_oldApp = makeEndpoint.main("engines:oldApp", <EmptyPayload>_, <OldAppState>_);
/** Opens the system's picker, and looks at what is in the folder. */
export const ipc_oldAppPick = makeEndpoint.main("engines:oldAppPick", <EmptyPayload>_, <OldAppFolder>_);
/** Brings these parts over from the folder of the last pick. */
export const ipc_oldAppRun = makeEndpoint.main("engines:oldAppRun", <{ parts: OldAppPart[] }>_, <OldAppResult>_);
