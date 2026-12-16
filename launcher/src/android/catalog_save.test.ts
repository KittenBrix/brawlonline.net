import fs from "fs";
import os from "os";
import path from "path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { saveStoreDir, titleDataDir } from "../dolphin/mods/save_import";
import { seedCatalogSave } from "./catalog_save";

const TITLE = "0001000052534245";
const HASH = "aed72aa8382bb68d".repeat(4);

describe("a room's save on the phone", () => {
  let root: string;
  let saveDir: string;
  let userFolder: string;
  let data: string;

  beforeEach(async () => {
    root = await fs.promises.mkdtemp(path.join(os.tmpdir(), "catalog-save-"));
    // games.ts saveDir: the title's `data` folder itself.
    saveDir = path.join(root, "games", "rex", "save", "data");
    userFolder = path.join(root, "User");
    data = titleDataDir(saveStoreDir(userFolder, HASH), TITLE);
    await fs.promises.mkdir(saveDir, { recursive: true });
    await fs.promises.writeFile(path.join(saveDir, "advsv0.bin"), "the makers' save");
  });

  afterEach(async () => {
    await fs.promises.rm(root, { recursive: true, force: true });
  });

  const seed = () => seedCatalogSave({ id: "rex", saveDir }, HASH, TITLE, userFolder);
  const saved = () => fs.promises.readFile(path.join(data, "advsv0.bin"), "utf8");

  it("starts from the makers' save", async () => {
    await seed();
    expect(await saved()).toBe("the makers' save");
  });

  it("keeps what the game saved after that", async () => {
    await seed();
    await fs.promises.writeFile(path.join(data, "advsv0.bin"), "played on");
    await seed();
    expect(await saved()).toBe("played on");
  });

  it("does nothing for a game with no save in the catalog", async () => {
    await seedCatalogSave({ id: "x" }, HASH, TITLE, userFolder);
    expect(fs.existsSync(data)).toBe(false);
  });
});
