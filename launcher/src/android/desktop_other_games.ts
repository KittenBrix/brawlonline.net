// desktop_other_games.ts - the games the player added on the phone (other_games.ts) with the desktop's backend on. That
// backend reads a disc image by its path with DolphinTool; a phone has neither, only a document of Android's picker. So
// those games stay the page's: they are put in the backend's list, and a call about one of them is answered here. Every
// other game's goes on to the backend.
import type { ModBuild, ModsEvent, ModsState } from "../dolphin/mods/types";
import { callApp, changeDesktopEvent, ipcMain, ipcRenderer } from "./electron_shim";
import {
  addOtherGame,
  isOtherGameId,
  otherGameBuild,
  otherGameProblem,
  otherGames,
  playOtherGame,
  removeOtherGame,
  renameOtherGame,
} from "./other_games";

/** The added games, as last read: an event of the backend can't wait for the file. */
let added: ModBuild[] = [];
async function read(): Promise<void> {
  added = (await otherGames()).map(otherGameBuild);
}
const withAdded = (state: ModsState): ModsState => ({ ...state, builds: [...state.builds, ...added] });

function answer(name: string, handler: (payload: any) => Promise<unknown>) {
  ipcMain.handle(name, async (_event, payload) => ({ result: await handler(payload), payloadHash: "" }));
}
/** `name`, answered here for an added game (`key`: where the call has the game's id), else by the backend. */
function forAdded(name: string, key: "id" | "buildId", handler: (id: string, payload: any) => Promise<unknown>) {
  answer(name, async (payload) =>
    isOtherGameId(payload?.[key] ?? "") ? handler(payload[key], payload) : callApp(name, payload),
  );
}

async function getState(): Promise<ModsState> {
  const [state] = await Promise.all([callApp("mods_getState", {}), read()]);
  return withAdded(state);
}
/** The list changed: the pages hear of it as they do of the backend's own changes. */
async function tell(): Promise<void> {
  ipcRenderer.emitLocal("mods_event", { type: "state", state: await getState() });
}

answer("mods_getState", getState);
changeDesktopEvent("mods_event", (event: ModsEvent) =>
  event.type === "state" ? { ...event, state: withAdded(event.state) } : event,
);

answer("mods_addBuild", async () => {
  const game = await addOtherGame();
  if (!game) {
    throw new Error("No game picked.");
  }
  await tell();
  return { build: otherGameBuild(game) };
});
forAdded("mods_updateBuild", "id", async (id, { input }) => {
  const game = await renameOtherGame(id, input.name ?? "");
  await tell();
  return { build: otherGameBuild(game) };
});
forAdded("mods_removeBuild", "id", async (id) => {
  await removeOtherGame(id);
  await tell();
  return { success: true };
});
forAdded("mods_checkFiles", "id", async (id) => {
  const game = (await otherGames()).find((g) => g.id === id);
  if (!game) {
    throw new Error("That game is no longer on the list.");
  }
  // A file that is gone is said when it starts, not in the desktop's edit window.
  return { build: otherGameBuild(game), missing: [] };
});
forAdded("mods_playOffline", "buildId", async (id) => {
  const problem = await otherGameProblem(id);
  if (problem) {
    throw new Error(problem);
  }
  await playOtherGame(id);
  return { success: true };
});

const onlyOffline = async () => {
  throw new Error("Rooms with a game you added aren't on the phone yet: play it offline (its menu > Play offline).");
};
forAdded("mods_hashBuild", "id", onlyOffline);
forAdded("mods_host", "buildId", onlyOffline);
forAdded("mods_join", "buildId", onlyOffline);
forAdded("mods_onlineBuildOf", "id", async () => ({ build: null }));
forAdded("mods_saveInfo", "id", async () => ({ save: null }));
forAdded("mods_codeLists", "id", async () => ({
  codes: { on: [], yours: [] },
  lists: { own: [], ownFiles: [], recommended: [], dolphin: [] },
}));
forAdded("mods_databaseCodes", "id", async () => ({ codes: [] }));
forAdded("mods_setCodes", "id", async (_id, { codes }) => ({ codes }));
