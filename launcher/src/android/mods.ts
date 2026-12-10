// mods.ts - a mod of Project+ that plays online in P+'s flow (Cobalt X, REX; docs/design/pplus-mods.md) on Android:
// the logo's game menu switches the client to it, Play starts the player's built-in game of it (games.ts). As the
// desktop's mods/setup.ts onlineGameBuild and DolphinManager._launchPlusFamilyDolphin:
//   1. which built-in game here is a supported release of it (its card and boot file, plus_family.ts), the
//      catalog's newest release only (online_release.ts);
//   2. its card with Brawl Online's plugin and the netplay fixes the desktop puts on it (the menu, the waiting room's
//      stage, the random stage switch, substages): on the downloaded card itself ("inPlace", Settings > Game's Game
//      SD Cards, the phone's default: half the space) or on a copy (pponline-sd-<id>, the desktop's way);
//   3. the app starts it in Dolphin with that card and boot file (LauncherGame.java android:playMod).
import { createHash } from "crypto";
import { readFile, stat, writeFile } from "fs/promises";

import { buildCatalogRelease, onlineGame } from "@common/online_games";
import type { InstalledGame } from "../dolphin/games/types";
import {
  installPluginOnSdCard,
  loadPlugin,
  patchImage,
} from "../dolphin/install/sd_card";
import type { CardFile } from "../dolphin/mods/netplay_menu";
import {
  ipc_modsHasOnlineGame,
  ipc_modsOnlineBuildOf,
  ipc_modsPlayOnlineGame,
} from "../dolphin/mods/ipc";
import { netplayMenuFix } from "../dolphin/mods/netplay_menu";
import { netplayStageSwitchFix } from "../dolphin/mods/netplay_stages";
import { onNewestRelease } from "../dolphin/mods/online_release";
import type { PlusFamilyCard } from "../dolphin/mods/plus_family";
import {
  identifyPlusFamilyCard,
  plusFamilyGameSettings,
  plusFamilyPluginPath,
  plusFamilySdCardFolder,
} from "../dolphin/mods/plus_family";
import { roomStageFix } from "../dolphin/mods/room_stage";
import { substageFix } from "../dolphin/mods/stage_substages";
import { callApp } from "./electron_shim";
import { appPaths, settingsManager } from "./game";
import { games, playableGames, setRunningCatalogGame } from "./games";

const log = (message: string) => console.warn(`[mods] ${message}`);
const sha256 = (data: Uint8Array) =>
  createHash("sha256").update(data).digest("hex");

/** P+'s Netplay Launcher (the app fetches it when missing), which a mod without launcher files of its own boots. */
let pplusBoot: Promise<string> | null = null;
function pplusBootFile(): Promise<string> {
  pplusBoot ??= callApp("android:modBoot", {}).catch((err) => {
    pplusBoot = null;
    throw err;
  });
  return pplusBoot;
}

/** The player's built-in game that plays mm's game `gameId` online, and its card; null when none here does. */
async function onlineGameOf(
  gameId: string
): Promise<{ game: InstalledGame; card: PlusFamilyCard } | null> {
  const source = buildCatalogRelease(gameId);
  const newest =
    source && source.release === null
      ? await games()
          .newestRelease(source.catalogId)
          .catch(() => null)
      : null;
  const boot = await pplusBootFile();
  for (const game of await playableGames()) {
    const card = await identifyPlusFamilyCard(game, boot);
    if (
      card?.build.id === gameId &&
      (!source ||
        onNewestRelease(
          {
            catalogId: game.id,
            catalogRelease: game.release,
            parts: undefined,
          } as any,
          source.catalogId,
          newest
        ))
    ) {
      return { game, card };
    }
  }
  return null;
}

/** What the card got last time it was readied in place: the plugin and the fixes, and the card as they left it. */
type InPlaceRecord = {
  plugin: string;
  files: { sdPath: string; sha256: string }[];
  size: number;
  mtimeMs: number;
};

/** The card to play: the game's own with the plugin and fixes on it, or a copy of it with them. */
async function readyCard(
  game: InstalledGame,
  card: PlusFamilyCard
): Promise<string> {
  const folder = card.build.folder;
  const plugin = await loadPlugin(await callApp("android:onlinePlugin", {}));
  const files: CardFile[] = [
    ...(await netplayMenuFix(game.sdPath, folder, log)),
    ...(await roomStageFix(game.sdPath, folder, log)),
    ...(await netplayStageSwitchFix(game.sdPath, folder, card.build.id, log)),
    ...(await substageFix(game.sdPath, folder, log)),
  ];
  const pluginPath = plusFamilyPluginPath(folder);
  if (settingsManager.get().settings.modCardStorage === "copy") {
    const result = await installPluginOnSdCard({
      sourceImage: game.sdPath,
      outputDir: plusFamilySdCardFolder(appPaths().data, card.build.id),
      plugin,
      sdPath: pluginPath,
      files,
      log,
      inUse: false,
    });
    log(
      `Online plugin ${plugin.sha256.slice(0, 12)} on ${result.image} (${
        card.build.id
      }): ${result.action}`
    );
    return result.image;
  }
  // In place: written once, and again when the plugin, the fixes or the card changed (an update makes the card
  // again from its list, plugin and all gone: its record no longer matches).
  const recordFile = `${games().folder(game.id)}/online-plugin.json`;
  const want = {
    plugin: plugin.sha256,
    files: files.map((f) => ({ sdPath: f.sdPath, sha256: sha256(f.data) })),
  };
  const now = await stat(game.sdPath);
  const record = await readFile(recordFile, "utf8")
    .then((t) => JSON.parse(t) as InPlaceRecord)
    .catch(() => null);
  if (
    record &&
    record.size === now.size &&
    record.mtimeMs === now.mtimeMs &&
    JSON.stringify({ plugin: record.plugin, files: record.files }) ===
      JSON.stringify(want)
  ) {
    return game.sdPath;
  }
  await patchImage(game.sdPath, plugin.data, pluginPath, { log });
  for (const f of files) {
    await patchImage(game.sdPath, f.data, f.sdPath, { log });
  }
  const after = await stat(game.sdPath);
  await writeFile(
    recordFile,
    JSON.stringify({ ...want, size: after.size, mtimeMs: after.mtimeMs })
  );
  log(
    `Online plugin ${plugin.sha256.slice(0, 12)} and ${files.length} fixes on ${
      game.sdPath
    } (${card.build.id})`
  );
  return game.sdPath;
}

ipc_modsHasOnlineGame.main!.handle(async ({ gameId }) => ({
  has: (await onlineGameOf(gameId).catch(() => null)) != null,
}));

ipc_modsOnlineBuildOf.main!.handle(async ({ id }) => {
  const boot = await pplusBootFile();
  const game = (await playableGames()).find((g) => g.id === id);
  const card = game ? await identifyPlusFamilyCard(game, boot) : null;
  return { build: card ? { id: card.build.id, name: card.build.name } : null };
});

ipc_modsPlayOnlineGame.main!.handle(async ({ gameId }) => {
  const found = await onlineGameOf(gameId);
  if (!found) {
    return { status: "notSetUp" as const };
  }
  const { game, card } = found;
  const sdCard = await readyCard(game, card);
  await callApp("android:playMod", {
    card: sdCard,
    boot: card.bootFile,
    name: card.build.name,
    // Its folder on the card, whose netplay codeset EmissaryRecomp installs (Online.Mod; launch.ts folder).
    folder: card.build.folder,
    gameSettings: plusFamilyGameSettings(card),
  });
  setRunningCatalogGame(game.id);
  log(
    `${card.build.name} (${card.key}) started for ${onlineGame(gameId).name}`
  );
  return {
    status: "started" as const,
    id: card.build.id,
    name: card.build.name,
  };
});
