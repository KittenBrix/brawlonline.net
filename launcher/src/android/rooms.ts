// rooms.ts - Other Games rooms on Android (the Games page's Create room and Join; the desktop's dolphin/mods/
// ModsManager, docs/design/brawl-mods.md): the catalog games on this phone as the page's games, a room opened or
// joined in the app's Dolphin, whose room code (Online::ModsRoom) does the rest as on the desktop.
//
// What differs from the desktop:
//   - A game's build hash comes from the catalog, not from DolphinTool: the disc is NTSC-U Brawl (the phone's
//     imported disc: BRAWL_NTSC_U_DISC, its part in every Brawl build), the launcher's is its file's SHA-256, the
//     card's root the catalog's. So a phone's room is the desktop's room of the same game, and the other way round.
//   - A phone's room is no lobby: its game runs from the start (the launcher is behind Dolphin, so nobody would press
//     Start), and others join the running game. A phone joins any room's running game (never a lobby's starter),
//     after the desktop's warning, and takes the host's SD card where its own differs (`sd_sync` "yes": a copy, its
//     own card is never written over).
//   - No codes, saves of the player's own, or games added by hand: the catalog's games only.
// Dolphin gets the room as PPR_MODS_ROOM (the app's android:playRoom) and hands its state over in the Online folder
// (mods-room.json out, mods-request.json in), as the desktop's does.
import type { PublicModRoom } from "@accounts/types";
import { createHash } from "crypto";
import { readFile, rename, stat, unlink, writeFile } from "fs/promises";

import type { AccountsManager } from "../accounts/accounts_manager";
import { BRAWL_NTSC_U_DISC } from "../dolphin/brawl_disc";
import type { InstalledGame } from "../dolphin/games/types";
import { combineBuildHash } from "../dolphin/mods/build_hash_text";
import { ANDROID_SI_DEFAULTS, readDolphinControllers } from "../dolphin/mods/controllers";
import {
  ipc_modsAddBuild,
  ipc_modsCardCodesets,
  ipc_modsCheckFiles,
  ipc_modsCheckRoomCards,
  ipc_modsCodeLists,
  ipc_modsConfigureControllers,
  ipc_modsDatabaseCodes,
  ipc_modsDismissError,
  ipc_modsEvent,
  ipc_modsGetState,
  ipc_modsHashBuild,
  ipc_modsHost,
  ipc_modsImportSave,
  ipc_modsInspectFolder,
  ipc_modsJoin,
  ipc_modsJoinByCode,
  ipc_modsOpenSaveFolder,
  ipc_modsPlayOffline,
  ipc_modsRefreshControllers,
  ipc_modsRemoveBuild,
  ipc_modsRequest,
  ipc_modsSaveInfo,
  ipc_modsSetCodes,
  ipc_modsSetController,
  ipc_modsSetRoomGame,
  ipc_modsUpdateBuild,
} from "../dolphin/mods/ipc";
import { discLabel, matchRoom } from "../dolphin/mods/room_match";
import type {
  DolphinControllers,
  ModBuild,
  ModRoomBuild,
  ModRoomRequest,
  ModRoomStatus,
  ModsController,
  ModsJoinOptions,
  ModsJoinResult,
  ModsState,
} from "../dolphin/mods/types";
import { seedCatalogSave } from "./catalog_save";
import { callApp, ipcRenderer } from "./electron_shim";
import { appPaths, gameRunning, settingsManager } from "./game";
import { games, playableGames, setRunningCatalogGame } from "./games";
import { plainCard } from "./mods";
import {
  addOtherGame,
  isOtherGameId,
  otherGameBuild,
  otherGames,
  otherGameThere,
  playOtherGame,
  removeOtherGame,
  renameOtherGame,
} from "./other_games";

const log = (message: string) => console.warn(`[rooms] ${message}`);

const STATUS_FILE = "mods-room.json";
const REQUEST_FILE = "mods-request.json";
/** How long a room's Dolphin may take to show its game screen before "not running" means it closed. */
const START_GRACE_MS = 15_000;
const POLL_MS = 1000;

const NOT_ON_PHONE =
  "Adding mod folders, launcher files and cards is on the desktop only for now: Add game takes a disc image.";

/** NTSC-U Brawl's, the phone's imported disc (its setup takes no other). */
const BRAWL = {
  gameId: "RSBE01",
  revision: 1,
  gameTitle: "Super Smash Bros. Brawl",
  platform: "wii" as const,
  titleId: "0001000052534245",
};

/** A room code as players type it (mods_manager.ts normalizeRoomCode, whose module is the desktop's). */
function normalizeRoomCode(code: string): string | null {
  const c = code.trim().toUpperCase();
  return /^[A-Z0-9]{2,16}$/.test(c) ? c : null;
}

/** A build as a room shows it (mods_manager.ts roomBuild): its hash, name, disc and card. */
function roomBuild(build: ModBuild): ModRoomBuild {
  return {
    hash: build.hash!,
    name: build.name,
    disc: build.parts!.disc,
    discLabel: discLabel(build),
    sd: build.parts!.sdCard ?? "",
  };
}

let accounts: AccountsManager | null = null;

let running = false;
let runningBuildId: string | null = null;
let runningGameId: string | null = null;
let startedAt = 0;
let status: ModRoomStatus | null = null;
let lastError: string | null = null;
let controller: ModsController = "gc";
/** The controllers set up in the app's Dolphin (its User folder's Config), as the desktop's menu lists them. */
let controllers: DolphinControllers = { gc: [], wiimote: [] };
const roomGames: Record<string, string> = {};
let pollTimer: ReturnType<typeof setInterval> | null = null;

/** A launcher file's SHA-256, by its path, size and change time (read again when they change). */
const launcherHashes = new Map<string, { key: string; sha256: string }>();
async function launcherSha256(file: string): Promise<string> {
  const s = await stat(file);
  const key = `${s.size}:${Math.floor(s.mtimeMs)}`;
  const known = launcherHashes.get(file);
  if (known?.key === key) {
    return known.sha256;
  }
  const sha256 = createHash("sha256")
    .update(await readFile(file))
    .digest("hex");
  launcherHashes.set(file, { key, sha256 });
  return sha256;
}

const buildId = (gameId: string) => `catalog:${gameId}`;

/** A catalog game on the phone as the page's game (a ModBuild), its hash as the desktop's for the same files. */
async function buildOf(game: InstalledGame): Promise<ModBuild | null> {
  if (!game.launcherPath) {
    // A card-only game boots the disc with the card's codes (card_codes.ts): not on a phone yet.
    return null;
  }
  const launcher = await launcherSha256(game.launcherPath).catch((err) => {
    log(`${game.name}'s launcher: ${err}`);
    return null;
  });
  if (!launcher) {
    return null;
  }
  const parts = { disc: BRAWL_NTSC_U_DISC, launcher, sd: true, sdCard: game.cardRoot ?? null };
  return {
    id: buildId(game.id),
    name: `${game.name} ${game.release}`,
    autoName: false,
    builtIn: true,
    catalogId: game.id,
    catalogRelease: game.release,
    discPath: settingsManager.get().settings?.isoPath || "",
    launcherPath: game.launcherPath,
    sdPath: game.sdPath,
    ...BRAWL,
    hash: combineBuildHash(parts),
    parts,
    hashKey: "android",
    sdHashKey: "android",
    plusFamily: null,
  };
}

async function builds(): Promise<ModBuild[]> {
  const out: ModBuild[] = [];
  for (const game of await playableGames()) {
    const build = await buildOf(game);
    if (build) {
      out.push(build);
    }
  }
  // The games the player added (other_games.ts: Play offline only for now).
  for (const game of await otherGames()) {
    out.push(otherGameBuild(game));
  }
  return out;
}

async function findBuild(id: string): Promise<{ build: ModBuild; game: InstalledGame }> {
  if (isOtherGameId(id)) {
    throw new Error("Rooms with a game you added aren't on the phone yet: play it offline (its menu > Play offline).");
  }
  for (const game of await playableGames()) {
    if (buildId(game.id) === id) {
      const build = await buildOf(game);
      if (build) {
        return { build, game };
      }
    }
  }
  throw new Error("That game is not on this phone: download it first.");
}

async function state(): Promise<ModsState> {
  return {
    builds: await builds(),
    running,
    status,
    lastError,
    controller,
    controllers,
    hashing: {},
    runningBuildId: running ? runningBuildId : null,
    discAlone: { [BRAWL_NTSC_U_DISC]: combineBuildHash({ disc: BRAWL_NTSC_U_DISC, launcher: null, sd: false }) },
    roomGames: { ...roomGames },
    search: false,
    offline: false,
  };
}

async function emitState(): Promise<void> {
  try {
    void ipc_modsEvent.main!.trigger({ type: "state", state: await state() });
  } catch (err) {
    log(`state: ${err}`);
  }
}

const onlineDir = () => appPaths().online;

async function readStatus(): Promise<ModRoomStatus | null> {
  try {
    const value = JSON.parse(await readFile(`${onlineDir()}/${STATUS_FILE}`, "utf8")) as ModRoomStatus;
    return value && typeof value === "object" && value.version === 1 ? value : null;
  } catch {
    return null;
  }
}

async function clearRoomFiles(): Promise<void> {
  for (const name of [REQUEST_FILE, STATUS_FILE]) {
    await unlink(`${onlineDir()}/${name}`).catch(() => undefined);
  }
}

async function writeRequest(request: ModRoomRequest): Promise<void> {
  const id = `${Date.now().toString(16)}-${Math.random().toString(16).slice(2)}`;
  const file = `${onlineDir()}/${REQUEST_FILE}`;
  await writeFile(`${file}.tmp`, JSON.stringify({ version: 1, id, ...request, createdAt: new Date().toISOString() }));
  await rename(`${file}.tmp`, file);
}

function stopPolling(): void {
  if (pollTimer) {
    clearInterval(pollTimer);
    pollTimer = null;
  }
}

/** While the room's Dolphin runs: its room as it last wrote it; once it closed, why the room ended (if it failed). */
async function poll(): Promise<void> {
  const next = await readStatus();
  const changed = JSON.stringify(next) !== JSON.stringify(status);
  if (next) {
    status = next;
  }
  if (!gameRunning() && Date.now() - startedAt > START_GRACE_MS) {
    const last = status;
    lastError = last?.error || (last?.session?.phase === "error" ? (last.session as any).error : "") || null;
    log(`the room's Dolphin closed${lastError ? `: ${lastError}` : ""}`);
    running = false;
    runningBuildId = null;
    status = null;
    setRunningCatalogGame(null);
    runningGameId = null;
    stopPolling();
    await emitState();
    return;
  }
  if (changed) {
    await emitState();
  }
}

/** Starts the game in the app's Dolphin with the room to open or join (PPR_MODS_ROOM's JSON). */
async function launch(build: ModBuild, game: InstalledGame, room: Record<string, unknown>): Promise<void> {
  if (running && gameRunning()) {
    throw new Error("Dolphin is already open. Close it first.");
  }
  await clearRoomFiles();
  // As the desktop's rooms (ModsManager.launch): the card as it came, and the makers' save the first time.
  await plainCard(game);
  // A save that can't be fetched (offline): the one downloaded with the game still goes in.
  await games()
    .fetchSaves()
    .catch((err) => log(`fetching saves: ${err}`));
  const saveDir = (await playableGames()).find((g) => g.id === game.id)?.saveDir;
  // The Dolphin User folder: the Online folder's parent.
  const userFolder = appPaths().online.replace(/\/[^/]*$/, "");
  await seedCatalogSave({ id: game.id, saveDir }, build.hash!, BRAWL.titleId, userFolder).catch((err) =>
    log(`starting ${build.name}'s save from its catalog's: ${err}`),
  );
  await callApp("android:playRoom", {
    card: build.sdPath,
    boot: build.launcherPath,
    name: build.name,
    room,
  });
  running = true;
  runningBuildId = build.id;
  runningGameId = game.id;
  setRunningCatalogGame(game.id);
  startedAt = Date.now();
  status = null;
  lastError = null;
  stopPolling();
  pollTimer = setInterval(() => void poll().catch((err) => log(`poll: ${err}`)), POLL_MS);
  await emitState();
}

async function lookupRoom(uid: string, code: string): Promise<PublicModRoom | null> {
  if (!accounts) {
    throw new Error("Not signed in.");
  }
  const result = await accounts.modRoom(uid, code);
  if (result.ok) {
    return result.value;
  }
  if (result.error.code === "unknown_room") {
    return null;
  }
  throw new Error(result.error.message);
}

async function join(options: ModsJoinOptions): Promise<ModsJoinResult> {
  const code = normalizeRoomCode(options.code);
  if (!code) {
    throw new Error("Enter the room's code.");
  }
  const { build, game } = await findBuild(options.buildId);
  // A phone joins the room's running game (never a lobby's start): the host's game comes to it, so it asks first,
  // as the desktop asks whoever cannot boot with the others.
  if (!options.trustHost) {
    const room = options.uid ? await lookupRoom(options.uid, code).catch(() => null) : null;
    if (!room) {
      throw new Error("Room not found.");
    }
    return {
      outcome: "warning",
      buildId: build.id,
      code,
      hostName: room.hostName ?? "",
      codes: room.build.codes ?? [],
      ...(room.build.name ? { roomName: room.build.name } : {}),
      gameName: build.name,
    };
  }
  log(`joining room ${code} with ${build.name} (${build.hash!.slice(0, 8)})`);
  await launch(build, game, {
    join: code,
    build: roomBuild(build),
    controller,
    // The host's card where this one differs, as a copy: the downloaded card is never written over.
    sd_sync: "yes",
  });
  return { outcome: "joining" };
}

ipc_modsGetState.main!.handle(async () => state());
ipc_modsHashBuild.main!.handle(async ({ id }) => ({ build: (await findBuild(id)).build }));
ipc_modsCheckFiles.main!.handle(async ({ id }) => {
  if (isOtherGameId(id)) {
    const game = (await otherGames()).find((g) => g.id === id);
    if (!game) {
      throw new Error("That game is no longer on the list.");
    }
    // A file that is gone: said when it starts (android:playDisc), not in the desktop's edit window.
    return { build: otherGameBuild(game), missing: [] };
  }
  return { build: (await findBuild(id)).build, missing: [] };
});

ipc_modsHost.main!.handle(async (options) => {
  const { build, game } = await findBuild(options.buildId);
  log(`opening a ${options.public ? "public" : "private"} room of ${build.name} (${build.hash!.slice(0, 8)})`);
  await launch(build, game, {
    host: true,
    build: roomBuild(build),
    public: options.public,
    controller,
  });
  return { success: true };
});

ipc_modsJoin.main!.handle(async (options) => join(options));

ipc_modsJoinByCode.main!.handle(async ({ uid, code: typed }) => {
  const code = normalizeRoomCode(typed);
  if (!code) {
    throw new Error("Enter the room's code.");
  }
  const room = await lookupRoom(uid, code);
  if (!room) {
    throw new Error("Room not found.");
  }
  const list = await builds();
  const match = matchRoom(room.build, list, undefined, roomGames[room.build.hash]);
  if (!match.joinable || !match.build || match.discOnly) {
    log(`room ${code} (${room.build.name}): no game here plays it`);
    return { outcome: "no-game", name: room.build.name, hash: room.build.hash, discLabel: room.build.discLabel, room };
  }
  return join({ buildId: match.build.id, code, uid });
});

ipc_modsSetRoomGame.main!.handle(async ({ roomHash, buildId: id }) => {
  if (id) {
    roomGames[roomHash] = id;
  } else {
    delete roomGames[roomHash];
  }
  await emitState();
  return { success: true };
});

// The host's card is taken as a copy where it differs (join's sd_sync): nothing to ask before.
ipc_modsCheckRoomCards.main!.handle(async ({ buildIds }) => ({
  checks: Object.fromEntries(buildIds.map((id) => [id, { kind: "same" as const }])),
}));

ipc_modsRequest.main!.handle(async ({ request }) => {
  if (!running) {
    throw new Error("No room is open.");
  }
  await writeRequest(request);
  return { success: true };
});

ipc_modsSetController.main!.handle(async ({ controller: next }) => {
  controller = next;
  if (running) {
    await writeRequest({ op: "controller", controller: next }).catch(() => undefined);
  }
  await emitState();
  return { success: true };
});
/** Dolphin's User folder: the one its Online folder is in (the launcher's, as the desktop starts its Dolphin with -u). */
const dolphinUserDir = () => onlineDir().replace(/\/Online\/?$/, "");

async function refreshControllers(): Promise<void> {
  const read = await readDolphinControllers(dolphinUserDir(), ANDROID_SI_DEFAULTS);
  // Port 1 with no device of its own plays the touch controls.
  const next = { ...read, gc: read.gc.map((c) => (c.device ? c : { ...c, label: "Touch controls" })) };
  if (JSON.stringify(next) !== JSON.stringify(controllers)) {
    controllers = next;
    await emitState();
  }
}

// Back from Dolphin's settings (the app's CLOSED event after Configure): what they set.
ipcRenderer.on("dolphin_dolphinEvent", (_e: unknown, event: { type?: string } | undefined) => {
  if (event?.type === "CLOSED") {
    void refreshControllers().catch(() => undefined);
  }
});

ipc_modsRefreshControllers.main!.handle(async () => {
  await refreshControllers().catch((err) => log(`reading Dolphin's controllers: ${err}`));
  return { success: true };
});
ipc_modsDismissError.main!.handle(async () => {
  lastError = null;
  await emitState();
  return { success: true };
});
// The menu's Configure: the app sets up the controller connected now (its buttons guessed onto GameCube port 1) and
// opens Dolphin's settings for it, where any button can be changed; the menu reads them again when it next opens.
ipc_modsConfigureControllers.main!.handle(async () => {
  await callApp("android:configureControllers", {});
  return { success: true };
});

// A disc image the player adds (other_games.ts; the page's Add game asks Android's file picker, whatever it passes),
// to play offline. No mod folders, launcher files, cards, codes or saves of the player's own yet.
ipc_modsAddBuild.main!.handle(async () => {
  const game = await addOtherGame();
  if (!game) {
    throw new Error("No game picked.");
  }
  await emitState();
  return { build: otherGameBuild(game) };
});
ipc_modsUpdateBuild.main!.handle(async ({ id, input }) => {
  if (!isOtherGameId(id) || !input.name) {
    throw new Error(NOT_ON_PHONE);
  }
  const game = await renameOtherGame(id, input.name);
  await emitState();
  return { build: otherGameBuild(game) };
});
ipc_modsRemoveBuild.main!.handle(async ({ id }) => {
  if (!isOtherGameId(id)) {
    throw new Error("Delete a game in its panel's menu: the Games page's catalog games are the launcher's.");
  }
  await removeOtherGame(id);
  await emitState();
  return { success: true };
});
ipc_modsInspectFolder.main!.handle(async () => {
  throw new Error(NOT_ON_PHONE);
});
ipc_modsCardCodesets.main!.handle(async () => ({ sets: [] }));
ipc_modsPlayOffline.main!.handle(async ({ buildId: id }) => {
  if (!isOtherGameId(id)) {
    throw new Error("Play offline is on the desktop only for now: open a private room to play alone.");
  }
  if (!(await otherGameThere(id))) {
    throw new Error("This game's file can't be opened any more (moved or deleted?): remove it and add it again.");
  }
  await playOtherGame(id);
  return { success: true };
});
ipc_modsCodeLists.main!.handle(async () => ({
  codes: { on: [], yours: [] },
  lists: { own: [], ownFiles: [], recommended: [], dolphin: [] },
}));
ipc_modsSetCodes.main!.handle(async ({ codes }) => ({ codes }));
ipc_modsDatabaseCodes.main!.handle(async () => ({ codes: [] }));
ipc_modsSaveInfo.main!.handle(async () => ({ save: null }));
ipc_modsImportSave.main!.handle(async () => {
  throw new Error("Importing a save is on the desktop only for now.");
});
ipc_modsOpenSaveFolder.main!.handle(async () => {
  throw new Error("A game's save folder is not reachable on a phone.");
});

/** The accounts the room lookups ask (main.ts). */
export function setupRooms(accountsManager: AccountsManager): void {
  accounts = accountsManager;
}

/** The room's game, while its Dolphin runs (games.ts keeps its files as they are meanwhile). */
export function roomGameRunning(): string | null {
  return running ? runningGameId : null;
}
