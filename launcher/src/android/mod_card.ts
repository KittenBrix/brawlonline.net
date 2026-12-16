// mod_card.ts - a downloaded mod's one SD card on the phone, readied and put back as the desktop does it
// (dolphin/install/sd_card_in_place.ts): matchmaking writes our plugin and the netplay fixes into the card and keeps
// the card's own files beside it; an Other Games room takes them off first, so it plays the card as it came.
import { FatImage } from "@brawl_assets/fat32";
import { Fat32Volume } from "@brawl_assets/fat32_writer";
import { readFile, unlink } from "fs/promises";

import { SdCardInUseError, sha256 } from "../dolphin/install/sd_card";
import { cardOnlineFiles, prepareCardInPlace } from "../dolphin/install/sd_card_in_place";
import { PLUS_FAMILY_BUILDS, plusFamilyPluginPath } from "../dolphin/mods/plus_family";

type Log = (message: string) => void;

export async function readyCardInPlace(opts: {
  image: string;
  /** The netplay fixes are made again from the card's own files when this changes (another app version). */
  key: string;
  pluginPath: string;
  plugin: Buffer;
  makeFiles: () => Promise<{ sdPath: string; data: Buffer }[]>;
  inUse?: boolean;
  log?: Log;
}): Promise<void> {
  const { image, inUse, log } = opts;
  const files = await cardOnlineFiles(image, opts.key, opts.makeFiles, { inUse, log });
  await prepareCardInPlace({ image, files: [{ sdPath: opts.pluginPath, data: opts.plugin }, ...files], inUse, log });
}

/** The card as it came. `recordFile`: what an older app noted of the plugin it wrote, keeping nothing of the card's. */
export async function plainModCard(opts: {
  image: string;
  recordFile: string;
  inUse?: boolean;
  log?: Log;
}): Promise<void> {
  const { image, recordFile, inUse, log } = opts;
  await prepareCardInPlace({ image, files: [], inUse, log, prune: false });
  await dropOldPlugin(image, recordFile, inUse, log);
}

/** The plugin an older app wrote: ours (its SHA-256 is in the record), so it is deleted. Its fixes stay. */
async function dropOldPlugin(image: string, recordFile: string, inUse?: boolean, log?: Log): Promise<void> {
  const record = await readFile(recordFile, "utf8")
    .then((t) => JSON.parse(t) as { plugin?: string })
    .catch(() => null);
  if (!record) {
    return;
  }
  const paths = [...new Set(PLUS_FAMILY_BUILDS.map((b) => plusFamilyPluginPath(b.folder)))];
  const ours: string[] = [];
  const fat = await FatImage.open(image);
  try {
    for (const sdPath of paths) {
      const entry = await fat.stat(sdPath);
      if (entry && !entry.isDirectory && sha256(await fat.readFile(sdPath)) === record.plugin) {
        ours.push(sdPath);
      }
    }
  } finally {
    await fat.close();
  }
  if (ours.length > 0) {
    if (inUse) {
      throw new SdCardInUseError(`The SD card ${image} needs a change, but another of our games has it open.`);
    }
    const vol = await Fat32Volume.open(image, { writable: true });
    try {
      for (const sdPath of ours) {
        await vol.delete(sdPath);
      }
      await vol.flush();
    } finally {
      await vol.close();
    }
    log?.(`SD card ${image}: deleted the plugin an older app wrote (${ours.join(", ")})`);
  }
  await unlink(recordFile);
}
