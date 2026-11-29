// Starting EmissaryRecomp for Play (docs/design/brawl-recompiled.md §8.2): the same game the
// netplay Dolphin boots, set up in the recomp's own UserData before each start.
//
// - the online SD card (`pponline-sd/sd.raw`: P+ with our plugin) as `UserData/sd.raw`, a hard
//   link (never a copy of 2 GB), opened read-only (BRAWL_SD_VOLATILE_WRITES: the game's writes stay
//   in memory, as Dolphin's WiiSDCardAllowWrites=False);
// - P+'s netplay codeset from that card (`/Project+/NETPLAY.GCT` + `gc.txt`) as
//   `UserData/Codes/RSBE01.gct`: the recomp installs codes itself, there is no launcher DOL;
// - the Brawl save template (`<netplay>/pplus/NetplaySave`) as `UserData/NAND`, fresh each start,
//   with the netplay Dolphin's own Brawl save in it: `title/00010000/52534245/data` is a link
//   (a junction on Windows) to that folder of the netplay NAND, so the name tags, rules and records
//   are the same in both engines and what either game writes is in the other's next start (Sarah's
//   board: "the recomp should share the sd card or whatever as dolphin, so the name tags are on
//   both"). Dolphin plays online on that save too (only Other Games' whole-machine sessions run on a
//   temporary NAND), and nothing online reads the save beyond what the session syncs
//   (docs/game-code.md, "Online determinism"). Without a save P+ boots with there, the template's
//   own copy plays, as before;
// - Config.toml: the extracted disc, and the game's own 16:9 mode (Dolphin pins SYSCONF IPL.AR on;
//   the game frames its camera, and screen KOs, by it), whatever the player chose in F10;
// - BRAWL_ONLINE_CORE: the netplay Dolphin's User folder (Config/Dolphin.ini with the [Online]
//   settings, Online/ with the account and the room hand-off files, Logs/, the replays), which the
//   recomp's in-process Brawl Online core reads as Dolphin does (docs/design/brawl-online-core.md
//   §10). Without it the recomp plays no one online. Its Config/GCPadNew.ini is the recomp's
//   controls too, and the launcher adds BRAWL_ONLINE_DOLPHIN (the netplay Dolphin's executable) for
//   Dolphin's Controllers window over the game (manager.ts).
//
// SPDX-License-Identifier: GPL-3.0-or-later

import { FatImage } from "@brawl_assets/fat32";
import fs from "fs";
import path from "path";
import { removeTree } from "utils/remove_tree";

import { brawlSaveDir, isUsableBrawlSave, listBrawlSaveFiles } from "../install/brawl_save";

export const NETPLAY_CODESET = "/Project+/NETPLAY.GCT";
export const NETPLAY_GECKO_CONFIG = "/Project+/gc.txt";

export type EmissaryLaunchInput = {
  /** The recomp's UserData (`<emissary-recomp>/UserData`). */
  userData: string;
  /** The extracted disc (`.../game/DATA`). */
  gameFolder: string;
  /** The online card the netplay Dolphin would boot (`pponline-sd/sd.raw`). */
  sdCardImage: string;
  /** The Brawl save template folder (`<netplay>/pplus/NetplaySave`), holding `title/...`. */
  netplaySave: string;
  /** The netplay Dolphin's NAND root (`<User>/Wii`, or its NANDRootPath): its Brawl save is the recomp's. */
  netplayNand: string;
  /** The netplay Dolphin's User folder: the core's (BRAWL_ONLINE_CORE). */
  onlineUserFolder: string;
};

/** The User folder's Config/ files of the `-C` systems the core reads (its config layer: Dolphin.ini, GFX.ini, Logger.ini). */
const CONFIG_FILES: Record<string, string> = { Dolphin: "Dolphin.ini", GFX: "GFX.ini", Logger: "Logger.ini" };

export type ConfigIniOverride = { file: string; section: string; key: string; value: string };

/**
 * The `-C <System>.<Section>.<Key>=<Value>` settings of a Dolphin command line, which the recomp's
 * core can't be given (it reads the User folder's Config/*.ini only): the launcher writes them into
 * those files before a recomp starts: the logging Dolphin gets on every Play (LOGGING_CONFIG_ARGS,
 * so the core writes Logs/dolphin.log), and in test mode the extra arguments (the staging servers,
 * PPO_DOLPHIN_EXTRA_ARGS). Other systems (SYSCONF.) are left out.
 */
export function configIniOverrides(args: readonly string[]): ConfigIniOverride[] {
  const out: ConfigIniOverride[] = [];
  for (let i = 0; i + 1 < args.length; i++) {
    if (args[i] !== "-C" && args[i] !== "--config") {
      continue;
    }
    const m = /^([^.=]+)\.([^.=]+)\.([^=]+)=(.*)$/.exec(args[i + 1]);
    if (m && CONFIG_FILES[m[1]]) {
      out.push({ file: CONFIG_FILES[m[1]], section: m[2], key: m[3], value: m[4] });
    }
    i++;
  }
  return out;
}

/** Sets `key = value` in `[section]` of a TOML text (adding either), leaving every other line as it was. */
export function setTomlValue(text: string, section: string, key: string, value: string): string {
  const lines = text.length ? text.split(/\r?\n/) : [];
  let start = -1;
  for (let i = 0; i < lines.length; i++) {
    if (lines[i].trim() === `[${section}]`) {
      start = i;
      break;
    }
  }
  const entry = `${key} = ${value}`;
  if (start < 0) {
    while (lines.length && lines[lines.length - 1].trim() === "") {
      lines.pop();
    }
    if (lines.length) {
      lines.push("");
    }
    lines.push(`[${section}]`, entry, "");
    return lines.join("\n");
  }
  let end = lines.length;
  for (let i = start + 1; i < lines.length; i++) {
    if (/^\s*\[/.test(lines[i])) {
      end = i;
      break;
    }
  }
  const keyLine = new RegExp(`^\\s*${key.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\s*=`);
  for (let i = start + 1; i < end; i++) {
    if (keyLine.test(lines[i])) {
      lines[i] = entry;
      return lines.join("\n");
    }
  }
  let at = end;
  while (at > start + 1 && lines[at - 1].trim() === "") {
    at--;
  }
  lines.splice(at, 0, entry);
  return lines.join("\n");
}

/** A TOML basic string. */
export const tomlString = (s: string) => JSON.stringify(s);

/** The Config.toml the recomp starts with: the player's own, with what online play needs set. */
export function emissaryConfig(existing: string, gameFolder: string): string {
  let text = setTomlValue(existing, "paths", "dvd_root", tomlString(gameFolder.replace(/\\/g, "/")));
  text = setTomlValue(text, "video", "widescreen", "true");
  // 0 is the original 4:3, which turns the game's widescreen mode off; any other shows 16:9 or more.
  if (/^\s*aspect_mode\s*=\s*0\s*$/m.test(text)) {
    text = setTomlValue(text, "video", "aspect_mode", "1");
  }
  return text.endsWith("\n") ? text : text + "\n";
}

async function linkOrReplace(target: string, link: string) {
  await fs.promises.rm(link, { force: true });
  try {
    await fs.promises.link(target, link);
  } catch (err) {
    throw new Error(
      `Could not link the SD card into EmissaryRecomp's folder (${err instanceof Error ? err.message : err}). ` +
        "It must be on the same drive as the game files.",
    );
  }
}

/**
 * Takes away the link `linkBrawlSave` made in `nand` (never the folder it points to). Node's
 * recursive rm doesn't follow a link either; this keeps the player's save out of every delete of
 * the recomp's folder whatever does it.
 */
export async function unlinkBrawlSave(nand: string): Promise<void> {
  const link = brawlSaveDir(nand);
  const st = await fs.promises.lstat(link).catch(() => null);
  if (st?.isSymbolicLink()) {
    await fs.promises.unlink(link);
  }
}

/**
 * Makes `nand`'s Brawl save folder a link to the one in `netplayNand` when that one is a save P+
 * boots with (the launcher seeds it before Play); returns whether it did. Otherwise `nand` keeps
 * what it has (the template's copy).
 */
export async function linkBrawlSave(nand: string, netplayNand: string): Promise<boolean> {
  const own = path.resolve(brawlSaveDir(netplayNand));
  const files = await listBrawlSaveFiles(own);
  if (!files || !isUsableBrawlSave(files)) {
    return false;
  }
  await unlinkBrawlSave(nand);
  const link = brawlSaveDir(nand);
  await removeTree(link);
  await fs.promises.mkdir(path.dirname(link), { recursive: true });
  await fs.promises.symlink(own, link, "junction");
  return true;
}

/** What the playback program's UserData links to in Play's (seedPlaybackUserData): HD texture packs. */
const SHARED_FOLDERS = ["texture_replacements"];

/** Takes away seedPlaybackUserData's links in `userData` (never what they point to). */
export async function unlinkShared(userData: string): Promise<void> {
  for (const name of SHARED_FOLDERS) {
    const link = path.join(userData, name);
    const st = await fs.promises.lstat(link).catch(() => null);
    if (st?.isSymbolicLink()) {
      await fs.promises.unlink(link);
    }
  }
}

/**
 * The playback program's UserData (EmissaryRecomp.prepareForPlayback) before a start, from Play's:
 * the player's settings (Config.toml, copied each time: a change made in a replay's window is not
 * kept), the shader caches when Play's are newer (no pipelines compiled again), and Play's HD
 * texture packs (a link). prepareEmissaryLaunch then does the rest, as for Play.
 */
export async function seedPlaybackUserData(playUserData: string, userData: string): Promise<void> {
  await fs.promises.mkdir(userData, { recursive: true });
  const config = await fs.promises.readFile(path.join(playUserData, "Config.toml"), "utf8").catch(() => null);
  if (config !== null) {
    await fs.promises.writeFile(path.join(userData, "Config.toml"), config);
  }
  const cache = path.join(playUserData, "Cache");
  for (const name of await fs.promises.readdir(cache).catch(() => [] as string[])) {
    const from = path.join(cache, name);
    const to = path.join(userData, "Cache", name);
    const [a, b] = await Promise.all([
      fs.promises.stat(from).catch(() => null),
      fs.promises.stat(to).catch(() => null),
    ]);
    if (a?.isFile() && (!b || a.mtimeMs > b.mtimeMs)) {
      await fs.promises.mkdir(path.dirname(to), { recursive: true });
      await fs.promises.copyFile(from, to).catch(() => undefined);
    }
  }
  for (const name of SHARED_FOLDERS) {
    const target = path.resolve(playUserData, name);
    const link = path.join(userData, name);
    if (!(await fs.promises.lstat(link).catch(() => null)) && (await fs.promises.stat(target).catch(() => null))) {
      await fs.promises.symlink(target, link, "junction");
    }
  }
}

/** Prepares `input.userData` for a start; returns the environment the program needs. */
export async function prepareEmissaryLaunch(
  input: EmissaryLaunchInput,
  log?: (message: string) => void,
): Promise<Record<string, string>> {
  const { userData } = input;
  await fs.promises.mkdir(path.join(userData, "Codes"), { recursive: true });

  const config = path.join(userData, "Config.toml");
  const existing = await fs.promises.readFile(config, "utf8").catch(() => "");
  await fs.promises.writeFile(config, emissaryConfig(existing, input.gameFolder));

  await linkOrReplace(input.sdCardImage, path.join(userData, "sd.raw"));

  const card = await FatImage.open(input.sdCardImage);
  try {
    await fs.promises.writeFile(path.join(userData, "Codes", "RSBE01.gct"), await card.readFile(NETPLAY_CODESET));
    await fs.promises.writeFile(path.join(userData, "Codes", "gc.txt"), await card.readFile(NETPLAY_GECKO_CONFIG));
  } finally {
    await card.close();
  }

  const nand = path.join(userData, "NAND");
  await unlinkBrawlSave(nand);
  await removeTree(nand);
  await fs.promises.cp(input.netplaySave, nand, { recursive: true });
  const shared = await linkBrawlSave(nand, input.netplayNand);
  log?.(
    shared
      ? `EmissaryRecomp plays with the netplay Dolphin's Brawl save (${brawlSaveDir(input.netplayNand)})`
      : `EmissaryRecomp: no Brawl save in ${brawlSaveDir(input.netplayNand)}; it plays with P+'s template`,
  );

  return { BRAWL_SD_VOLATILE_WRITES: "1", BRAWL_ONLINE_CORE: path.resolve(input.onlineUserFolder) };
}

/** A Gecko code list's header and terminator (USB Loader GX's .gct). */
const GCT_HEADER = Buffer.from("00d0c0de00d0c0de", "hex");
const GCT_END = Buffer.from("f000000000000000", "hex");

/** A code a game runs alone in EmissaryRecomp (Other Games' codes: ModOnCode's parts it needs). */
export type EmissaryModCode = { name: string; kind: "gecko" | "ar"; lines: string[] };

/**
 * One .gct holding `base`'s codes (a mod's own code list, or null) and then `codes`' Gecko codes.
 * Action Replay codes have no place in a Gecko list: they are left out, and so is a Gecko code with
 * a line that is not two words of hex. Returns the list (null when there are no codes at all) and
 * the names of the codes left out.
 */
export function mergeGeckoCodes(
  base: Buffer | null,
  codes: readonly EmissaryModCode[],
): { gct: Buffer | null; skipped: string[] } {
  let body: Buffer = Buffer.alloc(0);
  if (base) {
    if (base.length < GCT_HEADER.length || !base.subarray(0, GCT_HEADER.length).equals(GCT_HEADER)) {
      throw new Error("The mod's code list (RSBE01.GCT) is not a Gecko code list.");
    }
    body = base.subarray(GCT_HEADER.length);
    if (body.length >= GCT_END.length && body.subarray(body.length - GCT_END.length).equals(GCT_END)) {
      body = body.subarray(0, body.length - GCT_END.length);
    }
  }
  const skipped: string[] = [];
  const added: Buffer[] = [];
  for (const code of codes) {
    const words =
      code.kind === "gecko" ? code.lines.map((line) => /^\s*([0-9a-f]{8})\s+([0-9a-f]{8})\s*$/i.exec(line)) : [null];
    if (words.length === 0 || words.some((m) => !m)) {
      skipped.push(code.name);
      continue;
    }
    added.push(...words.map((m) => Buffer.from(m![1] + m![2], "hex")));
  }
  if (!base && added.length === 0) {
    return { gct: null, skipped };
  }
  return { gct: Buffer.concat([GCT_HEADER, body, ...added, GCT_END]), skipped };
}

/**
 * The mod's codes on an SD card image: the first top folder (by name) with an `RSBE01.GCT`, as the
 * recomp picks them from a card folder (gecko.cpp FindCodes), with that folder's `gc.txt` (null
 * when it has none). Null when the card has no codes.
 */
export async function readCardCodes(
  card: FatImage,
): Promise<{ folder: string; gct: Buffer; gcTxt: Buffer | null } | null> {
  const folders = (await card.readdir("/"))
    .filter((e) => e.isDirectory && e.name !== "." && e.name !== "..")
    .map((e) => e.name)
    .sort();
  for (const folder of folders) {
    if (await card.exists(`/${folder}/RSBE01.GCT`)) {
      const gcTxt = (await card.exists(`/${folder}/gc.txt`)) ? await card.readFile(`/${folder}/gc.txt`) : null;
      return { folder, gct: await card.readFile(`/${folder}/RSBE01.GCT`), gcTxt };
    }
  }
  return null;
}

export type EmissaryModLaunchInput = {
  /** The recomp's UserData (`<emissary-recomp>/UserData`): Play's, which sets it all up again at its next start. */
  userData: string;
  /** The extracted disc (`.../game/DATA`). */
  gameFolder: string;
  /** The game's SD card image, or null for none. */
  sdCardImage: string | null;
  /** The codes the player has on for the game (Other Games' Codes), after the card's own. */
  codes: readonly EmissaryModCode[];
  /** The Brawl save template folder (`<netplay>/pplus/NetplaySave`): the rest of the NAND. */
  netplaySave: string;
  /** The game's own Brawl save, as Dolphin keeps it for that game (`<User>/Saves/<hash>/title/.../data`). */
  buildSave: string;
};

/**
 * Prepares `input.userData` for a game of Other Games played alone in the recomp (no Brawl Online
 * core, so nobody online): the game's card as `UserData/sd.raw` (a hard link, opened read-only as
 * for Play: the game's writes stay in memory, so the player's card is never changed), its codes as
 * `UserData/Codes/RSBE01.gct` (the recomp reads codes from a card folder, not from an image), and
 * the NAND with the game's own save linked in, the one Dolphin plays that game with. Returns the
 * environment the program needs.
 */
export async function prepareEmissaryModLaunch(
  input: EmissaryModLaunchInput,
  log?: (message: string) => void,
): Promise<Record<string, string>> {
  const { userData } = input;
  const codesDir = path.join(userData, "Codes");
  await fs.promises.mkdir(codesDir, { recursive: true });

  const config = path.join(userData, "Config.toml");
  const existing = await fs.promises.readFile(config, "utf8").catch(() => "");
  let text = setTomlValue(existing, "paths", "dvd_root", tomlString(input.gameFolder.replace(/\\/g, "/")));
  // "vanilla" would load no codes; a card folder name, none from Codes/.
  text = setTomlValue(text, "mods", "sd_codes", tomlString(""));
  await fs.promises.writeFile(config, text.endsWith("\n") ? text : text + "\n");

  // A card folder would be used before sd.raw (sd_card.cpp): the launcher never makes one.
  if (await fs.promises.stat(path.join(userData, "SD")).catch(() => null)) {
    throw new Error(`EmissaryRecomp has an SD folder of its own (${path.join(userData, "SD")}): remove it first.`);
  }

  let cardCodes: Awaited<ReturnType<typeof readCardCodes>> = null;
  const sdRaw = path.join(userData, "sd.raw");
  if (input.sdCardImage) {
    await linkOrReplace(input.sdCardImage, sdRaw);
    const card = await FatImage.open(input.sdCardImage);
    try {
      cardCodes = await readCardCodes(card);
    } finally {
      await card.close();
    }
    log?.(
      cardCodes
        ? `EmissaryRecomp: the card's codes are /${cardCodes.folder}/RSBE01.GCT`
        : "EmissaryRecomp: the card has no codes",
    );
  } else {
    await fs.promises.rm(sdRaw, { force: true });
  }

  const { gct, skipped } = mergeGeckoCodes(cardCodes?.gct ?? null, input.codes);
  if (skipped.length > 0) {
    log?.(`EmissaryRecomp: left out code(s) it can't run: ${skipped.join(", ")}`);
  }
  const gctPath = path.join(codesDir, "RSBE01.gct");
  const gcTxtPath = path.join(codesDir, "gc.txt");
  if (gct) {
    await fs.promises.writeFile(gctPath, gct);
  } else {
    await fs.promises.rm(gctPath, { force: true });
  }
  if (cardCodes?.gcTxt) {
    await fs.promises.writeFile(gcTxtPath, cardCodes.gcTxt);
  } else {
    await fs.promises.rm(gcTxtPath, { force: true });
  }

  const nand = path.join(userData, "NAND");
  await unlinkBrawlSave(nand);
  await removeTree(nand);
  await fs.promises.cp(input.netplaySave, nand, { recursive: true });
  // The template's Brawl save is P+'s: a game of Other Games never starts from it (template_saves.ts).
  const link = brawlSaveDir(nand);
  await removeTree(link);
  await fs.promises.mkdir(path.dirname(link), { recursive: true });
  await fs.promises.mkdir(input.buildSave, { recursive: true });
  await fs.promises.symlink(path.resolve(input.buildSave), link, "junction");
  log?.(`EmissaryRecomp plays with the game's own save (${input.buildSave})`);

  return input.sdCardImage ? { BRAWL_SD_VOLATILE_WRITES: "1" } : {};
}
