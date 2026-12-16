// catalog_save.ts - a catalog game's room starts from its makers' save (their rules: items off), once, as the
// desktop's ModsManager.seedCatalogSave does: a game's save store is <User>/Saves/<16 hex of its build hash>.
import { mkdir, stat, writeFile } from "fs/promises";

import { importSave, saveStoreDir } from "../dolphin/mods/save_import";

/** The desktop's mark in a store that started from the catalog's save (mods_manager.ts CATALOG_SAVE_MARK). */
const CATALOG_SAVE_MARK = ".catalog-save";

export async function seedCatalogSave(
  game: { id: string; saveDir?: string },
  buildHash: string,
  titleId: string,
  userFolder: string,
): Promise<void> {
  if (!game.saveDir) {
    return;
  }
  const store = saveStoreDir(userFolder, buildHash);
  const mark = `${store}/${CATALOG_SAVE_MARK}`;
  if (
    await stat(mark).then(
      (s) => s.isFile(),
      () => false,
    )
  ) {
    return;
  }
  await importSave({ source: game.saveDir, titleId, userFolder, buildHash });
  await mkdir(store, { recursive: true });
  await writeFile(mark, `${game.id}\n`);
}
