import { FatImage } from "@brawl_assets/fat32";
import { Fat32Volume } from "@brawl_assets/fat32_writer";
import { makeEmptyFat32Image } from "@brawl_assets/testing/fat_image";
import fs from "fs";
import os from "os";
import path from "path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { plusFamilyPluginPath } from "../dolphin/mods/plus_family";
import { plainModCard, readyCardInPlace } from "./mod_card";

const PLUGIN = plusFamilyPluginPath("rex_");
const MENU = "/rex_/pf/menu.bin";

describe("a mod's card on the phone", () => {
  let root: string;
  let card: string;
  let record: string;

  async function read(sdPath: string): Promise<string | null> {
    const fat = await FatImage.open(card);
    try {
      return (await fat.stat(sdPath)) ? (await fat.readFile(sdPath)).toString() : null;
    } finally {
      await fat.close();
    }
  }

  async function write(sdPath: string, text: string): Promise<void> {
    const vol = await Fat32Volume.open(card, { writable: true });
    await vol.writeFile(sdPath, Buffer.from(text));
    await vol.close();
  }

  const ready = (plugin: string) =>
    readyCardInPlace({
      image: card,
      key: "rex-0.5|test",
      pluginPath: PLUGIN,
      plugin: Buffer.from(plugin),
      makeFiles: async () => [{ sdPath: MENU, data: Buffer.from("menu for online") }],
    });

  beforeEach(async () => {
    root = await fs.promises.mkdtemp(path.join(os.tmpdir(), "mod-card-"));
    card = path.join(root, "sd.raw");
    record = path.join(root, "online-plugin.json");
    await makeEmptyFat32Image(card);
    await write(MENU, "the mod's menu");
  });

  afterEach(async () => {
    await fs.promises.rm(root, { recursive: true, force: true });
  });

  it("is put back as it came for a room, and readied again for matchmaking", async () => {
    await ready("our plugin");
    expect(await read(PLUGIN)).toBe("our plugin");
    expect(await read(MENU)).toBe("menu for online");

    await plainModCard({ image: card, recordFile: record });
    expect(await read(PLUGIN)).toBeNull();
    expect(await read(MENU)).toBe("the mod's menu");

    await ready("our plugin");
    expect(await read(PLUGIN)).toBe("our plugin");
    expect(await read(MENU)).toBe("menu for online");
  });

  it("loses the plugin an older app wrote with no copy of the card's own files", async () => {
    await write(PLUGIN, "old plugin");
    const sha = (await import("../dolphin/install/sd_card")).sha256(Buffer.from("old plugin"));
    await fs.promises.writeFile(record, JSON.stringify({ plugin: sha, files: [], size: 0, mtimeMs: 0 }));

    await plainModCard({ image: card, recordFile: record });
    expect(await read(PLUGIN)).toBeNull();
    expect(fs.existsSync(record)).toBe(false);
  });

  it("can still be put back after matchmaking on a card an older app patched", async () => {
    await write(PLUGIN, "old plugin");
    const sha = (await import("../dolphin/install/sd_card")).sha256(Buffer.from("old plugin"));
    await fs.promises.writeFile(record, JSON.stringify({ plugin: sha, files: [], size: 0, mtimeMs: 0 }));

    await ready("new plugin");
    await plainModCard({ image: card, recordFile: record });
    expect(await read(PLUGIN)).toBeNull();
  });

  it("is not written while a running game has it open, older app's plugin included", async () => {
    await write(PLUGIN, "old plugin");
    const sha = (await import("../dolphin/install/sd_card")).sha256(Buffer.from("old plugin"));
    await fs.promises.writeFile(record, JSON.stringify({ plugin: sha, files: [], size: 0, mtimeMs: 0 }));

    await expect(plainModCard({ image: card, recordFile: record, inUse: true })).rejects.toThrow("has it open");
    expect(await read(PLUGIN)).toBe("old plugin");
  });
});
