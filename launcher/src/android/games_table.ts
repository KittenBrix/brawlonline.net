// games_table.ts - the games table (common/games_table.ts: which mods and releases play online, their keys) on
// Android, as the desktop's Rust app gives it since 0.2.57 (src-tauri/crates/accounts/src/games_table.rs): the one
// kept from the last start at once, then the server's (`GET /v1/games`), kept for the next start. Without either, the
// built-in table stays. The page and these handlers share one copy of the table (one bundle).
import { readFile, rename, writeFile } from "fs/promises";

import { catalogGames, isGamesTable, setGamesTable } from "@common/games_table";
import type { GamesTable } from "@common/games_table";
import { ipc_gamesTableChanged, ipc_gamesTableGet } from "@common/games_table_ipc";

const log = (message: string) => console.warn(`[games table] ${message}`);
const current = (): GamesTable => ({ games: catalogGames() });

export function setupGamesTable(fetchTable: () => Promise<unknown>, userData: string): void {
  const file = `${userData}/games-table.json`;
  const kept = readFile(file, "utf8")
    .then((json) => {
      if (setGamesTable(JSON.parse(json))) log("the one kept from the last start is in place");
    })
    .catch(() => undefined);
  const asked = kept.then(async () => {
    try {
      const table = await fetchTable();
      if (!isGamesTable(table)) {
        log("the server's answer is not a games table: the one in place stays");
        return;
      }
      if (setGamesTable(table)) {
        log("the server's is in place");
        void ipc_gamesTableChanged.main!.trigger(current());
      }
      await writeFile(`${file}.tmp`, JSON.stringify(table));
      await rename(`${file}.tmp`, file);
    } catch (err) {
      log(`GET /v1/games: ${err}; the one in place stays`);
    }
  });
  // As the desktop: the page's first ask waits a few seconds for the server's.
  ipc_gamesTableGet.main!.handle(async () => {
    await Promise.race([asked, new Promise((resolve) => setTimeout(resolve, 4000))]);
    return current();
  });
}
