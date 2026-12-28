// @vitest-environment jsdom
// desktop_other_games.test.ts - with the desktop's backend on, the games the player added on the phone are still in the
// Games page's list and Add game is still the app's; and what the app keeps for itself is not told over by the desktop's.
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import type { ModsEvent, ModsState } from "../dolphin/mods/types";
import type * as Shim from "./electron_shim";

const LIST = "/files/launcher/other-games.json";
const files = new Map<string, string>();
vi.mock("fs/promises", () => {
  const readFile = async (file: string) => {
    if (!files.has(file)) {
      throw new Error(`ENOENT ${file}`);
    }
    return files.get(file)!;
  };
  const writeFile = async (file: string, text: string) => void files.set(file, text);
  const rename = async (from: string, to: string) => {
    files.set(to, files.get(from)!);
    files.delete(from);
  };
  return { readFile, writeFile, rename, default: { readFile, writeFile, rename } };
});

let shim: typeof Shim;
const calls: { name: string; payload: any }[] = [];
const MELEE = {
  canceled: false,
  uri: "content://a/melee.iso",
  fileName: "melee.iso",
  gameId: "GALE01",
  title: "Melee",
};
/** What the desktop's backend and the app answer. */
const answers: Record<string, () => unknown> = {
  mods_getState: () => ({ builds: [{ id: "built", name: "Project+" }], running: false }),
  mods_updateBuild: () => ({ build: { id: "built", name: "renamed" } }),
  mods_playOffline: () => ({ success: true }),
  "android:pickDisc": () => MELEE,
  "android:checkDisc": () => ({ ok: true }),
  "android:playDisc": () => ({}),
  "android:forgetDisc": () => ({}),
};

const ask = async (name: string, payload: unknown = {}) => (await shim.ipcRenderer.invoke(name, payload)).result;
const names = (state: ModsState) => state.builds.map((b) => b.name);
const heard: ModsEvent[] = [];

beforeAll(async () => {
  (window as any).fetch = vi.fn();
  (window as any).AndroidLauncherBridge = {
    invoke: (id: number, name: string, json: string) => {
      calls.push({ name, payload: JSON.parse(json) });
      const answer = answers[name];
      queueMicrotask(() =>
        answer
          ? window.__androidBridge!.resolve(id, JSON.stringify({ result: answer(), payloadHash: "" }))
          : window.__androidBridge!.reject(id, `nobody answers ${name}`),
      );
    },
    send: () => undefined,
    sendSync: (name: string) =>
      name === "android:paths"
        ? JSON.stringify({
            launcher: "/files/launcher",
            desktopBackend: { names: [], beginnings: ["android:", "gameAssets_"] },
          })
        : "null",
    shell: () => undefined,
  };
  shim = await import("./electron_shim");
  await import("./desktop_other_games");
  shim.ipcRenderer.on("mods_event", (_e, event) => heard.push(event));
});

beforeEach(() => {
  calls.length = 0;
  heard.length = 0;
});

describe("the games added on the phone, with the desktop's backend on", () => {
  it("Add game asks the phone's picker, and the game is in the list with the desktop's", async () => {
    const { build } = await ask("mods_addBuild", { input: { name: "", discPath: "" } });
    expect(build).toMatchObject({ name: "Melee", gameId: "GALE01" });
    expect(build.id).toMatch(/^phone:/);
    expect(calls.map((c) => c.name)).not.toContain("mods_addBuild");
    expect(names(await ask("mods_getState"))).toEqual(["Project+", "Melee"]);
    expect(names((heard.at(-1) as { state: ModsState }).state)).toEqual(["Project+", "Melee"]);
    expect(JSON.parse(files.get(LIST)!)).toHaveLength(1);
  });

  it("stay in the list when the desktop's backend tells of its own", () => {
    const state = { builds: [{ id: "built", name: "Project+" }], running: true };
    window.__androidBridge!.emitDesktop("mods_event", JSON.stringify({ type: "state", state }));
    expect(names((heard.at(-1) as { state: ModsState }).state)).toEqual(["Project+", "Melee"]);
    window.__androidBridge!.emitDesktop("mods_event", JSON.stringify({ type: "duplicate", name: "x" }));
    expect(heard.at(-1)).toEqual({ type: "duplicate", name: "x" });
  });

  it("play offline in the app; the desktop's games go on to its backend", async () => {
    const added = (await ask("mods_getState")).builds.at(-1);
    await ask("mods_playOffline", { buildId: added.id });
    expect(calls.at(-1)).toEqual({ name: "android:playDisc", payload: { uri: MELEE.uri, name: "Melee" } });
    await ask("mods_playOffline", { buildId: "built" });
    expect(calls.at(-1)).toEqual({ name: "mods_playOffline", payload: { buildId: "built" } });
    expect((await ask("mods_updateBuild", { id: "built", input: { name: "renamed" } })).build.name).toBe("renamed");
  });

  it("are renamed and removed here", async () => {
    const { id } = (await ask("mods_getState")).builds.at(-1);
    expect((await ask("mods_checkFiles", { id })).missing).toEqual([]);
    expect((await ask("mods_updateBuild", { id, input: { name: "SSBM" } })).build.name).toBe("SSBM");
    await expect(ask("mods_hashBuild", { id })).rejects.toThrow(/play it offline/);
    await ask("mods_removeBuild", { id });
    expect(names(await ask("mods_getState"))).toEqual(["Project+"]);
    expect(calls.map((c) => c.name)).not.toContain("mods_removeBuild");
  });
});

it("the desktop's word on what the app keeps itself (the characters' icons) is not heard", () => {
  const icons = vi.fn();
  shim.ipcRenderer.on("gameAssets_stateChanged", (_e, payload) => icons(payload));
  window.__androidBridge!.emitDesktop("gameAssets_stateChanged", '{"state":{"status":"NONE","manifest":null}}');
  expect(icons).not.toHaveBeenCalled();
  window.__androidBridge!.emit("gameAssets_stateChanged", '{"state":{"status":"READY","manifest":{}}}');
  expect(icons).toHaveBeenCalledOnce();
});
