// Each of the phone layout's swaps (.erb/configs/phone_layout.ts) still has the upstream file it replaces: one that
// upstream moved or renamed would leave the phone with the desktop's page, and no error.
import fs from "fs";
import path from "path";
import { expect, it } from "vitest";

import { ANDROID_SWAPS, SHARED_SWAPS, TAURI_SWAPS } from "../../../../.erb/configs/phone_layout";

const src = path.resolve(__dirname, "../../..");
const files = (fs.readdirSync(path.join(src, "renderer"), { recursive: true }) as string[]).map(
  (f) => `/renderer/${f.replace(/\\/g, "/")}`,
);

/** The files a pattern names: each of an alternation's. */
const named = (pattern: RegExp) => {
  const list = /\((.*)\)/.exec(pattern.source)?.[1];
  return list ? list.split("|").map((one) => new RegExp(pattern.source.replace(`(${list})`, one))) : [pattern];
};

// A wrapper the robot took out (.github/auto-update/repair-launcher.sh) replaces nothing.
const swaps = [...SHARED_SWAPS, ...ANDROID_SWAPS, ...TAURI_SWAPS].filter(({ by }) => fs.existsSync(by));

it.each(swaps)("$file is there, for $by", ({ file, within }) => {
  for (const one of [...named(file), ...(within ? [within] : [])]) {
    expect(
      files.filter((f) => one.test(f)),
      String(one),
    ).toHaveLength(1);
  }
});
