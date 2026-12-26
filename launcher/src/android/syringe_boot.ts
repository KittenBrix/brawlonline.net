// syringe_boot.ts - Syringe for a mod whose codes have none (Brawl Minus; docs/design/brawl-minus.md section 2), as the
// desktop's src-tauri/crates/dolphin_mods/src/syringe_boot.rs: without it the online plugin does not load. The two
// files are the desktop's own, put in the bundle from there (.erb/configs/webpack.config.android.ts).
//
// The codeset is part of the build's key (server/config/games.json `codes`), so a card gets exactly what the desktop
// writes or nothing: syringe_boot.test.ts holds the rules of the Rust tests.
import { FatImage } from "@brawl_assets/fat32";

import type { CardFile } from "../dolphin/mods/netplay_menu";
import { codeFolders } from "../dolphin/mods/plus_family";

export type SyringeFiles = { bootCodes: Buffer; core: Buffer };

/** The codesets a launcher boots whole (NETBOOST.GCT and BOOST.GCT are loaded by a code in these). */
const BOOTED = ["NETPLAY.GCT", "RSBE01.GCT"];
const GCT_HEADER = Buffer.from("00d0c0de00d0c0de", "hex");
const GCT_END = Buffer.from("f000000000000000", "hex");
const SYRINGE = Buffer.from("Syringe\0", "latin1");
/** BrawlEx's heap where P+Ex's codes put it: Syringe's is below it, and nowhere else is known to be free. */
const BRAWLEX_HEAP = Buffer.from("80b84500817ba5a0", "hex");
/** Where the code handler puts the codeset, and the end of the room for it. */
const CODES_ROOM = 0x80580000 - 0x80566528;
const ADDRESS = 0x01ffffff;

/** The desktop's files, or null in a build without them (the tests give their own). */
export function bundledSyringe(): SyringeFiles | null {
  const files = process.env.SYRINGE_FILES as unknown as { bootCodes: string; core: string } | undefined;
  return files ? { bootCodes: Buffer.from(files.bootCodes, "base64"), core: Buffer.from(files.core, "base64") } : null;
}

/** The addresses the boot codes hook. */
function hooks(bootCodes: Buffer): Set<number> {
  const out = new Set<number>();
  for (let at = 0; at + 8 <= bootCodes.length; at += 8 + 8 * bootCodes.readUInt32BE(at + 4)) {
    out.add(bootCodes.readUInt32BE(at) & ADDRESS);
  }
  return out;
}

/**
 * `gct` with Syringe's boot codes at its end; null when it has Syringe, is no codeset of BrawlEx's as P+Ex has it,
 * already has a code where they hook, or has no room for them.
 */
export function withSyringe(gct: Buffer, bootCodes: Buffer): Buffer | null {
  const whole =
    gct.length >= GCT_HEADER.length + GCT_END.length &&
    gct.subarray(0, 8).equals(GCT_HEADER) &&
    gct.subarray(gct.length - 8).equals(GCT_END);
  if (!whole || gct.includes(SYRINGE) || !gct.includes(BRAWLEX_HEAP) || gct.length + bootCodes.length > CODES_ROOM) {
    return null;
  }
  const hooked = hooks(bootCodes);
  for (let at = 0; at + 8 <= gct.length; at += 8) {
    // Any code of a line's place: a write (04) or a hook (C2, 06) of the address.
    const word = gct.readUInt32BE(at);
    if ([0x02, 0x03, 0x61].includes(word >>> 25) && hooked.has(word & ADDRESS)) {
      return null;
    }
  }
  return Buffer.concat([gct.subarray(0, gct.length - 8), bootCodes, GCT_END]);
}

/**
 * What a mod's card needs for the online plugin to load: its codesets with Syringe's codes, and `sy_core.rel`. Nothing
 * for a card with Syringe (every other mod's); a card it cannot read gets nothing.
 */
export async function syringeFix(
  image: string,
  folder: string,
  files: SyringeFiles | null,
  log?: (message: string) => void,
): Promise<CardFile[]> {
  let fat: FatImage | null = null;
  try {
    fat = files && (await FatImage.open(image));
    const out: CardFile[] = [];
    for (const codes of fat ? codeFolders(folder) : []) {
      for (const name of BOOTED) {
        const sdPath = `/${codes}/${name}`;
        if (!(await fat!.exists(sdPath))) {
          continue;
        }
        const data = withSyringe(await fat!.readFile(sdPath), files!.bootCodes);
        // One codeset with Syringe and one without is no card this knows.
        if (!data) {
          return [];
        }
        out.push({ sdPath, data });
      }
      if (out.length > 0) {
        break;
      }
    }
    if (out.length > 0) {
      log?.(`${folder}'s codes load no plugins: the card has Syringe's codes in ${out[0].sdPath}`);
      out.push({ sdPath: `/${folder}/pf/module/sy_core.rel`, data: files!.core });
    }
    return out;
  } catch (err) {
    log?.(`Could not check ${folder}'s plugin loader on ${image}: ${err instanceof Error ? err.message : String(err)}`);
    return [];
  } finally {
    await fat?.close().catch(() => undefined);
  }
}
