// The cases of src-tauri/crates/dolphin_mods/tests/cases/syringe_boot.rs, with the desktop's own files.
import { Fat32Volume } from "@brawl_assets/fat32_writer";
import { makeEmptyFat32Image } from "@brawl_assets/testing/fat_image";
import fs from "fs";
import os from "os";
import path from "path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";

import { syringeFix, withSyringe } from "./syringe_boot";

const SYRINGE_DIR = path.join(__dirname, "../../src-tauri/crates/dolphin_mods/src/syringe");
const files = {
  bootCodes: fs.readFileSync(path.join(SYRINGE_DIR, "boot_codes.bin")),
  core: fs.readFileSync(path.join(SYRINGE_DIR, "sy_core.rel")),
};
const BRAWLEX = Buffer.from("80b84500817ba5a0", "hex");
const gct = (...parts: Buffer[]) =>
  Buffer.concat([Buffer.from("00d0c0de00d0c0de", "hex"), ...parts, Buffer.from("f000000000000000", "hex")]);
const line = (hex: string) => Buffer.from(hex, "hex");

let root: string;
let cards = 0;
beforeAll(async () => {
  root = await fs.promises.mkdtemp(path.join(os.tmpdir(), "syringe-boot-"));
});
afterAll(async () => {
  await fs.promises.rm(root, { recursive: true, force: true });
});

async function fix(onCard: Record<string, Buffer>, folder: string) {
  const image = path.join(root, `card${cards++}.raw`);
  await makeEmptyFat32Image(image);
  const vol = await Fat32Volume.open(image, { writable: true });
  for (const [sdPath, data] of Object.entries(onCard)) {
    await vol.writeFile(sdPath, data);
  }
  await vol.close();
  const logs: string[] = [];
  return { made: await syringeFix(image, folder, files, (m) => logs.push(m)), logs };
}

describe("syringeFix", () => {
  it("gives a card without Syringe its codes and core (Brawl Minus)", async () => {
    const codes = gct(BRAWLEX);
    const { made, logs } = await fix(
      { "/Minusery/RSBE01.GCT": codes, "/Minusery/pf/menu2/a.pac": Buffer.of(1) },
      "Minusery",
    );
    expect(made.map((f) => f.sdPath)).toEqual(["/Minusery/RSBE01.GCT", "/Minusery/pf/module/sy_core.rel"]);
    expect(made[0].data.equals(gct(BRAWLEX, files.bootCodes))).toBe(true);
    expect(made[1].data.equals(files.core)).toBe(true);
    expect(logs).toHaveLength(1);
    // Once on the card, they are not added again.
    expect(withSyringe(made[0].data, files.bootCodes)).toBeNull();
  });

  it("leaves every other card alone", async () => {
    const withIt = gct(BRAWLEX, Buffer.from("Syringe\0", "latin1"));
    const others: Record<string, Buffer>[] = [
      { "/Mod/NETPLAY.GCT": withIt, "/Mod/RSBE01.GCT": withIt },
      { "/Mod/NETPLAY.GCT": gct(BRAWLEX), "/Mod/RSBE01.GCT": withIt },
      { "/Mod/RSBE01.GCT": gct(line("0400000000000000")) },
      { "/Mod/pf/menu2/a.pac": Buffer.of(1) },
    ];
    for (const card of others) {
      expect(await fix(card, "Mod")).toEqual({ made: [], logs: [] });
    }
    expect(await syringeFix(path.join(root, "none.raw"), "Mod", files)).toEqual([]);
    expect(await syringeFix(path.join(root, "none.raw"), "Mod", null)).toEqual([]);
  });

  it("leaves it out where a code hooks the same place, or without room", () => {
    const made = (...parts: Buffer[]) => withSyringe(gct(BRAWLEX, ...parts), files.bootCodes);
    // C2 and 04 at 0x800180A0
    expect(made(line("c20180a000000001"), Buffer.alloc(8))).toBeNull();
    expect(made(line("040180a000000001"), Buffer.alloc(8))).toBeNull();
    expect(made(line("c20180a400000001"), Buffer.alloc(8))).not.toBeNull();
    const room = 0x80580000 - 0x80566528 - files.bootCodes.length - 24;
    expect(made(Buffer.alloc(room))).not.toBeNull();
    expect(made(Buffer.alloc(room + 8))).toBeNull();
  });
});
