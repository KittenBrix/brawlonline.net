import { FatImage } from "@brawl_assets/fat32";
import { Fat32Volume } from "@brawl_assets/fat32_writer";
import { makeEmptyFat32Image } from "@brawl_assets/testing/fat_image";
import fs from "fs";
import os from "os";
import path from "path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { BRAWL_NTSC_U_DISC } from "../brawl_disc";
import { brawlSaveDir } from "../install/brawl_save";
import { emissaryCanPlay } from "../mods/types";
import { mergeGeckoCodes, prepareEmissaryModLaunch, readCardCodes } from "./launch";

const hex = (s: string) => Buffer.from(s.replace(/\s+/g, ""), "hex");
const HEADER = "00d0c0de 00d0c0de";
const END = "f0000000 00000000";

async function card(file: string, files: Record<string, Buffer>) {
  await makeEmptyFat32Image(file);
  const vol = await Fat32Volume.open(file, { writable: true });
  for (const [p, data] of Object.entries(files)) {
    await vol.writeFile(p, data);
  }
  await vol.close();
}

describe("mergeGeckoCodes", () => {
  const mod = hex(`${HEADER} 04001234 00000001 ${END}`);

  it("puts the player's Gecko codes after the mod's, before the terminator", () => {
    const { gct, skipped } = mergeGeckoCodes(mod, [
      { name: "Fixed camera", kind: "gecko", lines: ["0400abcd 00000002", " 0400abce   00000003 "] },
    ]);
    expect(skipped).toEqual([]);
    expect(gct).toEqual(hex(`${HEADER} 04001234 00000001 0400abcd 00000002 0400abce 00000003 ${END}`));
  });

  it("leaves out Action Replay codes and lines that are not two words of hex", () => {
    const { gct, skipped } = mergeGeckoCodes(mod, [
      { name: "AR", kind: "ar", lines: ["ABCD-1234-EFGH5"] },
      { name: "Broken", kind: "gecko", lines: ["0400abcd"] },
      { name: "Empty", kind: "gecko", lines: [] },
    ]);
    expect(skipped).toEqual(["AR", "Broken", "Empty"]);
    expect(gct).toEqual(mod);
  });

  it("makes a list of the player's codes alone, and none without codes", () => {
    expect(mergeGeckoCodes(null, [{ name: "c", kind: "gecko", lines: ["04000000 00000001"] }]).gct).toEqual(
      hex(`${HEADER} 04000000 00000001 ${END}`),
    );
    expect(mergeGeckoCodes(null, []).gct).toBeNull();
  });

  it("refuses a file that is not a code list", () => {
    expect(() => mergeGeckoCodes(Buffer.from("not a gct"), [])).toThrow(/not a Gecko code list/);
  });
});

describe("emissaryCanPlay", () => {
  const parts = (disc: string) => ({ disc, launcher: null, sd: true });
  it("is an unmodified NTSC-U Brawl disc, with or without a mod", () => {
    expect(emissaryCanPlay({ parts: parts(BRAWL_NTSC_U_DISC) })).toBe(true);
    expect(emissaryCanPlay({ parts: parts(BRAWL_NTSC_U_DISC), builtIn: true, builtInGame: "brawl" })).toBe(true);
  });
  it("is never another disc, a game not hashed yet, or the built-in Project+", () => {
    expect(emissaryCanPlay({ parts: parts("0".repeat(40)) })).toBe(false);
    expect(emissaryCanPlay({ parts: null })).toBe(false);
    expect(emissaryCanPlay({ parts: parts(BRAWL_NTSC_U_DISC), builtIn: true })).toBe(false);
  });
});

describe("prepareEmissaryModLaunch", () => {
  let tmp: string;
  let userData: string;
  let template: string;
  let buildSave: string;
  beforeEach(async () => {
    tmp = await fs.promises.mkdtemp(path.join(os.tmpdir(), "emissary-mods-"));
    userData = path.join(tmp, "UserData");
    template = path.join(tmp, "NetplaySave");
    await fs.promises.mkdir(brawlSaveDir(template), { recursive: true });
    await fs.promises.writeFile(path.join(brawlSaveDir(template), "autosv0.bin"), "P+'s save");
    await fs.promises.mkdir(path.join(template, "shared2", "sys"), { recursive: true });
    await fs.promises.writeFile(path.join(template, "shared2", "sys", "SYSCONF"), "sysconf");
    buildSave = path.join(tmp, "Saves", "0123456789abcdef", "title", "00010000", "52534245", "data");
  });
  afterEach(async () => {
    await fs.promises.rm(tmp, { recursive: true, force: true });
  });

  it("sets up the card, its codes with the player's, and the game's own save", async () => {
    const sd = path.join(tmp, "minus.raw");
    await card(sd, {
      "/apps/minus/boot.dol": Buffer.from("dol"),
      "/Minusery/RSBE01.GCT": hex(`${HEADER} 04001234 00000001 ${END}`),
      "/Minusery/gc.txt": Buffer.from("RSBE01:\nhooktype=1\n"),
      "/zzz/RSBE01.GCT": hex(`${HEADER} ${END}`),
    });
    await fs.promises.mkdir(userData, { recursive: true });
    await fs.promises.writeFile(path.join(userData, "Config.toml"), '[mods]\nsd_codes = "vanilla"\n');

    const env = await prepareEmissaryModLaunch({
      userData,
      gameFolder: path.join(tmp, "game", "DATA"),
      sdCardImage: sd,
      codes: [{ name: "c", kind: "gecko", lines: ["0400abcd 00000002"] }],
      netplaySave: template,
      buildSave,
    });

    expect(env).toEqual({ BRAWL_SD_VOLATILE_WRITES: "1" });
    expect((await fs.promises.stat(path.join(userData, "sd.raw"))).ino).toBe((await fs.promises.stat(sd)).ino);
    expect(await fs.promises.readFile(path.join(userData, "Codes", "RSBE01.gct"))).toEqual(
      hex(`${HEADER} 04001234 00000001 0400abcd 00000002 ${END}`),
    );
    expect(await fs.promises.readFile(path.join(userData, "Codes", "gc.txt"), "utf8")).toContain("hooktype=1");
    const config = await fs.promises.readFile(path.join(userData, "Config.toml"), "utf8");
    expect(config).toMatch(/^sd_codes = ""$/m);
    expect(config).toMatch(/^dvd_root = ".*game\/DATA"$/m);

    // The NAND is the template's, with the game's own save (not P+'s) linked in.
    const nand = path.join(userData, "NAND");
    expect(await fs.promises.readFile(path.join(nand, "shared2", "sys", "SYSCONF"), "utf8")).toBe("sysconf");
    expect((await fs.promises.lstat(brawlSaveDir(nand))).isSymbolicLink()).toBe(true);
    expect(await fs.promises.readdir(brawlSaveDir(nand))).toEqual([]);
    await fs.promises.writeFile(path.join(brawlSaveDir(nand), "autosv0.bin"), "the mod's save");
    expect(await fs.promises.readFile(path.join(buildSave, "autosv0.bin"), "utf8")).toBe("the mod's save");
    expect(await fs.promises.readFile(path.join(brawlSaveDir(template), "autosv0.bin"), "utf8")).toBe("P+'s save");
  });

  it("plays without a card: no sd.raw, no codes of a card before", async () => {
    await fs.promises.mkdir(path.join(userData, "Codes"), { recursive: true });
    await fs.promises.writeFile(path.join(userData, "sd.raw"), "Play's card");
    await fs.promises.writeFile(path.join(userData, "Codes", "RSBE01.gct"), "P+'s codes");
    await fs.promises.writeFile(path.join(userData, "Codes", "gc.txt"), "P+'s gc.txt");

    const env = await prepareEmissaryModLaunch({
      userData,
      gameFolder: path.join(tmp, "game", "DATA"),
      sdCardImage: null,
      codes: [],
      netplaySave: template,
      buildSave,
    });

    expect(env).toEqual({});
    expect(fs.existsSync(path.join(userData, "sd.raw"))).toBe(false);
    expect(fs.existsSync(path.join(userData, "Codes", "RSBE01.gct"))).toBe(false);
    expect(fs.existsSync(path.join(userData, "Codes", "gc.txt"))).toBe(false);
  });

  it("refuses an SD folder of the recomp's own, which it would use instead of the card", async () => {
    await fs.promises.mkdir(path.join(userData, "SD"), { recursive: true });
    await expect(
      prepareEmissaryModLaunch({
        userData,
        gameFolder: tmp,
        sdCardImage: null,
        codes: [],
        netplaySave: template,
        buildSave,
      }),
    ).rejects.toThrow(/SD folder/);
  });
});

describe("readCardCodes", () => {
  let tmp: string;
  beforeEach(async () => {
    tmp = await fs.promises.mkdtemp(path.join(os.tmpdir(), "emissary-card-"));
  });
  afterEach(async () => {
    await fs.promises.rm(tmp, { recursive: true, force: true });
  });

  it("is the first top folder with an RSBE01.GCT, as the recomp picks from a card folder", async () => {
    const sd = path.join(tmp, "sd.raw");
    await card(sd, {
      "/Project+/RSBE01.GCT": hex(`${HEADER} ${END}`),
      "/LegacyXP/RSBE01.GCT": hex(`${HEADER} 04000000 00000000 ${END}`),
      "/private/wii/x.bin": Buffer.from("x"),
    });
    const image = await FatImage.open(sd);
    try {
      const codes = await readCardCodes(image);
      expect(codes?.folder).toBe("LegacyXP");
      expect(codes?.gcTxt).toBeNull();
    } finally {
      await image.close();
    }
  });

  it("is null for a card without codes", async () => {
    const sd = path.join(tmp, "sd.raw");
    await card(sd, { "/private/wii/x.bin": Buffer.from("x") });
    const image = await FatImage.open(sd);
    try {
      expect(await readCardCodes(image)).toBeNull();
    } finally {
      await image.close();
    }
  });
});
