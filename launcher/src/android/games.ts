// games.ts - the built-in games' store (Settings > Mod Versions, the game chips; dolphin/games) on Android: the
// desktop's own Games class, run in the page, with its card work done by the app (EmissaryRecomp's GameCards.java):
// a card is up to 8 GB, and the page reaches files only through the bridge. What the page does itself is small: the
// catalog, the records (installed.json), the launcher files (a MB or two), the saves.
//
// The routes of a download are the desktop's: our store's pack by its list of files or its chunks, or the makers'
// plain card file (vBrawl), or the makers' zip (Brawl Minus), which the app reads by Range requests.
import { createHash } from "crypto";
import { mkdir, readFile, rename, stat, writeFile } from "fs/promises";

import { FatImage } from "@brawl_assets/fat32";
import { filePieceRuns } from "../dolphin/games/card_files";
import type { AssembleSource, CardFiles } from "../dolphin/games/card_files";
import {
  Games,
  GAMES_FOLDER,
  GamesCancelled,
  GamesError,
} from "../dolphin/games/games";
import {
  ipc_gamesCancel,
  ipc_gamesGetState,
  ipc_gamesInstall,
  ipc_gamesInstallRelease,
  ipc_gamesOnDisk,
  ipc_gamesOpenFolder,
  ipc_gamesRemove,
  ipc_gamesRemoveRelease,
  ipc_gamesState,
} from "../dolphin/games/ipc";
import type {
  PackIndex,
  PackProgress,
  RangeFetch,
} from "../dolphin/games/pack";
import type {
  CatalogGame,
  CatalogSource,
  InstalledGame,
  StoreFile,
} from "../dolphin/games/types";
import { callApp, ipcRenderer, shell } from "./electron_shim";
import { appPaths, gameRunning } from "./game";

const log = (message: string) => console.warn(`[games] ${message}`);

/** The site's catalog (dolphin/games/setup.ts catalogUrlFor, whose module is the desktop's main process). */
const CATALOG_URL = "https://brawlonline.net/downloads/games/catalog.json";

type Progress = {
  job: string;
  phase: PackProgress["phase"] | "unpack" | "copy";
  done: number;
  total: number;
};
const progressOf = new Map<string, (p: Progress) => void>();
ipcRenderer.on("android:cardProgress", (_event: unknown, p: Progress) =>
  progressOf.get(p.job)?.(p)
);

/**
 * A card job of the app's: its progress to `onProgress`, the store's cancel (`signal`) to the app. Rejects with the
 * app's error, or with the signal's reason once cancelled.
 */
async function appJob<T>(
  name: string,
  payload: Record<string, unknown>,
  signal: AbortSignal | undefined,
  onProgress: (p: {
    phase: PackProgress["phase"] | "unpack";
    done: number;
    total: number;
  }) => void
): Promise<T> {
  const job = `${name}-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
  progressOf.set(
    job,
    (p) =>
      p.phase !== "copy" &&
      onProgress({ phase: p.phase, done: p.done, total: p.total })
  );
  const cancel = () =>
    void callApp("android:cardCancel", { job }).catch(() => undefined);
  signal?.addEventListener("abort", cancel, { once: true });
  try {
    signal?.throwIfAborted();
    return (await callApp(name, { ...payload, job })) as T;
  } catch (err) {
    if (signal?.aborted) {
      throw signal.reason ?? err;
    }
    throw new GamesError(
      err instanceof Error ? err.message.replace(/^Error: /, "") : String(err)
    );
  } finally {
    signal?.removeEventListener("abort", cancel);
    progressOf.delete(job);
  }
}

const sha256 = (data: Uint8Array) =>
  createHash("sha256").update(data).digest("hex");

/** A card's file pieces (card_files.ts filePieceRuns), for the app to look for the pieces a new card needs. */
async function cardPieces(card: string): Promise<[number, number][][]> {
  let fat: FatImage | null = null;
  try {
    fat = await FatImage.open(card);
    return filePieceRuns(await fat.files());
  } catch {
    return [];
  } finally {
    await fat?.close().catch(() => undefined);
  }
}

type Opts = {
  launcherPath: string | null;
  sdPath: string;
  fetchRange: RangeFetch;
  signal: AbortSignal;
};

/** The launcher file (a MB or two, fetched here) when it is not the catalog's. Returns the bytes fetched. */
async function launcherFile(
  game: { launcher?: CatalogGame["launcher"] },
  launcherPath: string | null,
  fetchRange: RangeFetch,
  signal: AbortSignal
): Promise<number> {
  if (!game.launcher || !launcherPath) {
    return 0;
  }
  const have = await stat(launcherPath).then(
    async () => sha256(await readFile(launcherPath)),
    () => null
  );
  if (have === game.launcher.sha256) {
    return 0;
  }
  if (!game.launcher.url) {
    throw new GamesError(
      "The game's launcher file is not in the list of games."
    );
  }
  const data = await fetchRange(
    game.launcher.url,
    0,
    game.launcher.bytes - 1,
    signal
  );
  if (sha256(data) !== game.launcher.sha256) {
    throw new GamesError(
      "The game's launcher file is not what the list of games says."
    );
  }
  await writeFile(launcherPath, data);
  return data.length;
}

/** The desktop's store, its card work the app's. (Its private methods are replaced by name: the same steps.) */
class AndroidGames extends Games {}
const proto = AndroidGames.prototype as any;

// games.ts fromStore: the card by its chunks, from our store's pack or the makers' plain card file.
proto.fromStore = async function (
  this: any,
  game: CatalogGame,
  _index: PackIndex,
  parts: readonly (StoreFile | CatalogSource)[],
  opts: Opts
): Promise<number> {
  const have = await stat(opts.sdPath).then(
    (s) => s.size,
    () => 0
  );
  await this.ensureSpace(
    opts.sdPath.replace(/\/[^/]*$/, ""),
    Math.max(0, game.card.bytes - have),
    game
  );
  const fetched = await launcherFile(
    game,
    opts.launcherPath,
    opts.fetchRange,
    opts.signal
  );
  const plain =
    parts.length === 1 && "kind" in parts[0] && parts[0].kind === "card";
  const result = await appJob<{ fetchedBytes: number }>(
    "android:cardAssemble",
    {
      file: opts.sdPath,
      index: game.card.index,
      cardBytes: game.card.bytes,
      plain,
      parts: parts.map((p) => ({ url: p.url, bytes: p.bytes })),
    },
    opts.signal,
    (p) => this.setJob(game.id, p)
  );
  return fetched + result.fetchedBytes;
};

// games.ts fromList: the card by its list of files, made beside the one here (`<sd>.next`) and put in its place.
proto.fromList = async function (
  this: any,
  game: {
    id: string;
    name: string;
    release: string;
    launcher?: CatalogGame["launcher"];
    card: CatalogGame["card"];
  },
  _list: CardFiles,
  from: AssembleSource,
  opts: Opts & { local: string[] }
): Promise<number> {
  const next = `${opts.sdPath}.next`;
  const have = await stat(next).then(
    (s) => s.size,
    () => 0
  );
  await this.ensureSpace(
    opts.sdPath.replace(/\/[^/]*$/, ""),
    Math.max(0, game.card.bytes - have),
    game
  );
  const fetched = await launcherFile(
    game,
    opts.launcherPath,
    opts.fetchRange,
    opts.signal
  );
  const local = [];
  for (const card of opts.local.filter((c) => c !== next)) {
    this.setJob(game.id, { phase: "check", done: 0, total: game.card.bytes });
    local.push({ path: card, pieces: await cardPieces(card) });
  }
  const result = await appJob<{
    fetchedBytes: number;
    copiedBytes: number;
    keptBytes: number;
    checkMs: number;
    downloadMs: number;
  }>(
    "android:cardAssembleFiles",
    {
      file: next,
      list: game.card.files,
      cardBytes: game.card.bytes,
      local,
      from:
        from.kind === "packs"
          ? {
              kind: "packs",
              packs: from.packs.map((p) => ({ url: p.url, bytes: p.bytes })),
            }
          : from,
    },
    opts.signal,
    (p) => this.setJob(game.id, p)
  );
  try {
    await rename(next, opts.sdPath);
  } catch (err) {
    throw new GamesError(
      `${game.name}'s SD card could not be replaced (${
        err instanceof Error ? err.message : err
      }). ` + "Close the game if it is open, then try again."
    );
  }
  log(
    `${game.name} ${game.release}: card made from its list of files: ${result.copiedBytes} bytes copied from the ` +
      `cards here, ${result.keptBytes} kept, ${result.fetchedBytes} downloaded (check and copy ` +
      `${Math.round(result.checkMs / 1000)} s, download ${Math.round(
        result.downloadMs / 1000
      )} s)`
  );
  return fetched + result.fetchedBytes;
};

// games.ts fromSource: the makers' zip, read by the app (GameCards.java android:cardFromZip): the launcher file and
// the card out of it by Range requests, the card checked against the index. (Their rar downloads are not read
// anywhere: the catalog's reader leaves them out.)
proto.fromSource = async function (
  this: any,
  game: CatalogGame,
  source: CatalogSource,
  _index: PackIndex,
  opts: {
    launcherPath: string | null;
    sdPath: string;
    sameRelease: boolean;
    signal: AbortSignal;
  }
): Promise<number> {
  if (source.kind !== "zip") {
    throw new GamesError(
      `The makers' ${source.kind} download is not read on a phone.`
    );
  }
  if (!game.launcher || !opts.launcherPath) {
    throw new GamesError("This game has no download of its makers.");
  }
  const result = await appJob<{ fetchedBytes: number }>(
    "android:cardFromZip",
    {
      name: game.name,
      url: source.url,
      zipBytes: source.bytes,
      launcherEntry: source.launcherEntry,
      cardEntry: source.cardEntry,
      launcherFile: opts.launcherPath,
      launcherBytes: game.launcher.bytes,
      launcherSha256: game.launcher.sha256,
      file: opts.sdPath,
      cardBytes: game.card.bytes,
      index: game.card.index,
      sameRelease: opts.sameRelease,
    },
    opts.signal,
    (p) => this.setJob(game.id, p)
  );
  return result.fetchedBytes;
};

let store: AndroidGames | null = null;

/** The store (its folder is the game files' `games`, as the desktop's <netplay>/games). */
export function games(): AndroidGames {
  if (!store) {
    const root = `${appPaths().data}/${GAMES_FOLDER}`;
    store = new AndroidGames({
      root: () => root,
      catalogUrl: CATALOG_URL,
      freeBytes: async (folder) => {
        const free = await callApp("android:freeBytes", { path: folder }).catch(
          () => null
        );
        return typeof free === "number" ? free : null;
      },
      log,
      onChange: (state) => {
        void ipc_gamesState
          .main!.trigger(state)
          .catch((err: unknown) => console.error(err));
      },
    });
  }
  return store;
}

/** The games installed and whole (a download that stopped or files deleted are not). */
export async function playableGames(): Promise<InstalledGame[]> {
  return (await games().installed()).filter((g) => !g.missing && !g.partial);
}

/** The built-in game last started (mods.ts): while the game runs, its files are open and stay as they are. */
let startedGameId: string | null = null;
export function setRunningCatalogGame(id: string | null): void {
  startedGameId = id;
}
const runningGame = () => (gameRunning() ? startedGameId : null);

ipc_gamesGetState.main!.handle(async ({ refresh }) =>
  games().state({ refresh })
);

ipc_gamesInstall.main!.handle(async ({ id }) => {
  try {
    if (runningGame() === id) {
      throw new Error("Close the game first.");
    }
    return { ok: true as const, state: await games().install(id) };
  } catch (err) {
    return {
      ok: false as const,
      cancelled: err instanceof GamesCancelled,
      message: err instanceof Error ? err.message : String(err),
    };
  }
});

ipc_gamesInstallRelease.main!.handle(async ({ id, release, reason }) => {
  try {
    return {
      ok: true as const,
      state: await games().installRelease(id, release, reason),
    };
  } catch (err) {
    return {
      ok: false as const,
      cancelled: err instanceof GamesCancelled,
      message: err instanceof Error ? err.message : String(err),
    };
  }
});

ipc_gamesCancel.main!.handle(async () => {
  games().cancel();
  return { success: true };
});

ipc_gamesRemove.main!.handle(async ({ id }) => {
  if (runningGame() === id) {
    throw new Error("Close the game first.");
  }
  await games().remove(id);
  return { success: true };
});

ipc_gamesRemoveRelease.main!.handle(async ({ id, release }) => {
  await games().removeRelease(id, release);
  return { success: true };
});

ipc_gamesOnDisk.main!.handle(async () => games().onDisk());

// A game's folder, or with no id the folder of every game's files (Settings > Game's "Open Card Folder"): the app
// shows its files in the phone's Files app (AppFilesProvider.java).
ipc_gamesOpenFolder.main!.handle(async ({ id }) => {
  if (id !== "" && !/^[a-z0-9][a-z0-9-]*$/.test(id)) {
    throw new Error("Not a game.");
  }
  const folder =
    id === "" ? `${appPaths().data}/${GAMES_FOLDER}` : games().folder(id);
  await mkdir(folder, { recursive: true });
  await shell.openPath(folder);
  return { success: true };
});
