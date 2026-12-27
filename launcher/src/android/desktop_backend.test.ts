// @vitest-environment jsdom
// desktop_backend.test.ts - with the desktop's backend on, the page's calls carry the desktop's values both ways, and the
// app's own calls keep their plain JSON.
import { beforeAll, describe, expect, it, vi } from "vitest";

import type * as Shim from "./electron_shim";

let shim: typeof Shim;
const calls: { id: number; name: string; json: string }[] = [];
const bridge = () => window.__androidBridge!;

beforeAll(async () => {
  (window as any).fetch = vi.fn();
  (window as any).AndroidLauncherBridge = {
    invoke: (id: number, name: string, json: string) => calls.push({ id, name, json }),
    send: () => undefined,
    sendSync: (name: string) =>
      name === "android:paths"
        ? JSON.stringify({ desktopBackend: { names: ["checkValidIso"], beginnings: ["android:"] } })
        : JSON.stringify({ settings: { isoPath: { $ppo: "undefined" }, inputDelay: 3 } }),
    shell: () => undefined,
  };
  shim = await import("./electron_shim");
});

describe("the desktop's backend on", () => {
  it("sends and reads the desktop's values", async () => {
    const answer = shim.ipcRenderer.invoke("getReplays", { since: new Date(5), none: undefined });
    const { id, json } = calls.pop()!;
    expect(JSON.parse(json)).toEqual({ since: { $ppo: "date", v: 5 }, none: { $ppo: "undefined" } });
    bridge().resolve(id, '{"result":{"at":{"$ppo":"date","v":7}},"payloadHash":""}');
    expect((await answer).result.at).toEqual(new Date(7));
  });

  it("leaves the app's own calls as they were", () => {
    for (const name of ["android:systemInfo", "checkValidIso"]) {
      void shim.ipcRenderer.invoke(name, { path: "a", none: undefined });
      expect(calls.pop()!.json).toBe('{"path":"a","none":"__undefined"}');
    }
  });

  it("takes the settings whole, without this page's own defaults", () => {
    const { settings } = shim.ipcRenderer.sendSync("getAppSettingsSync");
    expect(settings).toEqual({ isoPath: undefined, inputDelay: 3 });
  });

  it("hands on its events", () => {
    const heard = vi.fn();
    shim.ipcRenderer.on("changed", (_e, payload) => heard(payload));
    bridge().emitDesktop("changed", '{"at":{"$ppo":"date","v":1}}');
    bridge().emitDesktop("nobody listens", "{}");
    expect(heard).toHaveBeenCalledExactlyOnceWith({ at: new Date(1) });
  });
});
