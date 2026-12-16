// other_games.ts - the Games page's Add game on Android. The desktop adds a disc image by its
// path and reads its header with DolphinTool (mods_manager.ts addBuild, disc_info.ts); here Android's file picker
// gives a document, which stays where it is (the app keeps its permission; OtherGames.java), and the app reads its
// header. The games are kept in a JSON file in the launcher's folder and listed with the catalog's (rooms.ts state);
// Play offline boots one in Dolphin as it is (android:playDisc). Not yet: rooms with them (a phone would hash the
// whole disc to find the room's), codes, cards and launcher files.
import { readFile, rename, writeFile } from "fs/promises";

import type { DiscPlatform, ModBuild } from "../dolphin/mods/types";
import { callApp } from "./electron_shim";
import { appPaths } from "./game";

const log = (message: string) => console.warn(`[other-games] ${message}`);

export type OtherGame = {
  id: string;
  name: string;
  /** The picked document (content://). */
  uri: string;
  fileName: string | null;
  gameId: string | null;
  title: string | null;
  platform: DiscPlatform | null;
  addedAt: string;
};

const PREFIX = "phone:";
export const isOtherGameId = (id: string) => id.startsWith(PREFIX);

const listFile = () => `${appPaths().launcher}/other-games.json`;

let cache: OtherGame[] | null = null;

export async function otherGames(): Promise<OtherGame[]> {
  if (!cache) {
    cache = await readFile(listFile(), "utf8")
      .then((t) => JSON.parse(t) as OtherGame[])
      .then((list) => (Array.isArray(list) ? list : []))
      .catch(() => []);
  }
  return cache;
}

async function save(list: OtherGame[]): Promise<void> {
  cache = list;
  const file = listFile();
  await writeFile(`${file}.tmp`, JSON.stringify(list, null, 2));
  await rename(`${file}.tmp`, file);
}

/** A game as the page's games list shows it (a ModBuild the player added: not built in, no hash). */
export function otherGameBuild(game: OtherGame): ModBuild {
  return {
    id: game.id,
    name: game.name,
    autoName: false,
    discPath: game.uri,
    launcherPath: null,
    sdPath: null,
    gameId: game.gameId,
    gameTitle: game.title,
    platform: game.platform,
    hash: null,
    parts: null,
    hashKey: null,
    plusFamily: null,
  };
}

const fileTitle = (fileName: string | null) =>
  (fileName ?? "Game").replace(/\.(iso|gcm|rvz|wia|wbfs|ciso|gcz|nkit\.iso|dol|elf|wad)$/i, "").trim() || "Game";

/** Android's file picker, then the disc's header: the game added (null when the player backed out). */
export async function addOtherGame(): Promise<OtherGame | null> {
  const picked: {
    canceled: boolean;
    uri?: string;
    fileName?: string;
    gameId?: string;
    title?: string;
    platform?: DiscPlatform;
  } = await callApp("android:pickDisc", {});
  if (picked.canceled || !picked.uri) {
    return null;
  }
  const list = await otherGames();
  const same = list.find((g) => g.uri === picked.uri);
  if (same) {
    return same;
  }
  if (!picked.gameId && !/\.(iso|gcm|rvz|wia|wbfs|ciso|gcz|dol|elf|wad)$/i.test(picked.fileName ?? "")) {
    await callApp("android:forgetDisc", { uri: picked.uri }).catch(() => undefined);
    // Games are often downloaded zipped: Dolphin can't play the zip, the disc image inside it.
    if (/\.(zip|7z|rar)$/i.test(picked.fileName ?? "")) {
      throw new Error(
        `${picked.fileName} is a compressed file. Extract it first (your Files app can), then add the ISO or RVZ inside.`,
      );
    }
    throw new Error(`${picked.fileName ?? "That file"} isn't a GameCube or Wii disc image (ISO, RVZ, WBFS, GCM, WIA).`);
  }
  const game: OtherGame = {
    id: `${PREFIX}${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`,
    name: picked.title || fileTitle(picked.fileName ?? null),
    uri: picked.uri,
    fileName: picked.fileName ?? null,
    gameId: picked.gameId ?? null,
    title: picked.title ?? null,
    platform: picked.platform ?? null,
    addedAt: new Date().toISOString(),
  };
  await save([...list, game]);
  log(`added ${game.name} (${game.gameId ?? "no header read"})`);
  return game;
}

export async function removeOtherGame(id: string): Promise<void> {
  const list = await otherGames();
  const game = list.find((g) => g.id === id);
  if (!game) {
    return;
  }
  await save(list.filter((g) => g.id !== id));
  await callApp("android:forgetDisc", { uri: game.uri }).catch(() => undefined);
}

export async function renameOtherGame(id: string, name: string): Promise<OtherGame> {
  const list = await otherGames();
  const game = list.find((g) => g.id === id);
  if (!game) {
    throw new Error("That game is no longer on the list.");
  }
  const next = { ...game, name: name.trim() || game.name };
  await save(list.map((g) => (g.id === id ? next : g)));
  return next;
}

/** Its file still readable (not moved, deleted or on a removed card). */
/** Why an added game can't play now (its file gone, or one Dolphin can't open: OtherGames.java), or null. */
export async function otherGameProblem(id: string): Promise<string | null> {
  const gone = "This game's file can't be opened any more (moved or deleted?): remove it and add it again.";
  const game = (await otherGames()).find((g) => g.id === id);
  if (!game) {
    return gone;
  }
  const { ok, why }: { ok?: boolean; why?: string | null } = await callApp("android:checkDisc", { uri: game.uri });
  return ok === true ? null : why || gone;
}

export async function playOtherGame(id: string): Promise<OtherGame> {
  const game = (await otherGames()).find((g) => g.id === id);
  if (!game) {
    throw new Error("That game is no longer on the list.");
  }
  await callApp("android:playDisc", { uri: game.uri, name: game.name });
  log(`started ${game.name} offline`);
  return game;
}
