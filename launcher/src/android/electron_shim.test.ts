// @vitest-environment jsdom
// electron_shim.test.ts - the Android shim's calls to the app: deadlines, missing endpoints, HTTP streams and fetch.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

type Call = { callId: number; name: string; payload: any };
let calls: Call[] = [];
let shim: typeof import("./electron_shim");

const bridge = () => window.__androidBridge!;
const answer = (callId: number, result: unknown) =>
  bridge().resolve(callId, JSON.stringify({ result, payloadHash: "" }));
const stream = (id: number, e: Record<string, unknown>) =>
  bridge().emit("__androidStream", JSON.stringify({ id, ...e }));
const lastCall = (name: string) => [...calls].reverse().find((c) => c.name === name)!;
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

beforeAll(async () => {
  (window as any).fetch = vi.fn(async () => new Response("page"));
  (window as any).AndroidLauncherBridge = {
    invoke: (callId: number, name: string, payloadJson: string) =>
      calls.push({ callId, name, payload: JSON.parse(payloadJson) }),
    send: () => undefined,
    sendSync: () => "null",
    shell: () => undefined,
  };
  shim = await import("./electron_shim");
});
beforeEach(() => {
  calls = [];
});
afterEach(() => {
  vi.useRealTimers();
});

describe("deadlines", () => {
  it("rejects a call the app never answers after 2 minutes", async () => {
    vi.useFakeTimers();
    const p = shim.callApp("android:systemInfo", {});
    const settled = vi.fn();
    p.catch(settled);
    await vi.advanceTimersByTimeAsync(119_000);
    expect(settled).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(2_000);
    expect(settled).toHaveBeenCalledWith(
      expect.objectContaining({
        message: expect.stringContaining("android:systemInfo"),
      }),
    );
  });

  it("waits as long as it takes for a picker, a download or a game", () => {
    for (const name of [
      "android:pickDisc",
      "showOpenDialog",
      "downloadDolphin",
      "android:playRoom",
      "emissary_install",
    ]) {
      expect(shim.callDeadline(name)).toBeNull();
    }
    expect(shim.callDeadline("android:httpStream")).toBe(30_000);
    expect(shim.callDeadline("mods_getState")).toBe(120_000);
  });

  it("an answer in time clears the deadline", async () => {
    vi.useFakeTimers();
    const p = shim.callApp("android:systemInfo", {});
    answer(lastCall("android:systemInfo").callId, { appVersion: "x" });
    await expect(p).resolves.toEqual({ appVersion: "x" });
  });
});

describe("missing endpoints", () => {
  it("counts each endpoint the app has no handler for", async () => {
    const a = shim.ipcRenderer.invoke("mods_doThing", {});
    bridge().reject(lastCall("mods_doThing").callId, "Not available on Android yet (mods_doThing)");
    await expect(a).rejects.toThrow();
    const b = shim.ipcRenderer.invoke("mods_doThing", {});
    bridge().reject(lastCall("mods_doThing").callId, "Not available on Android yet (mods_doThing)");
    await expect(b).rejects.toThrow();
    const c = shim.callApp("android:other", {});
    bridge().reject(lastCall("android:other").callId, "disk full");
    await expect(c).rejects.toThrow("disk full");
    expect(shim.unhandledEndpoints()).toEqual([{ name: "mods_doThing", count: 2 }]);
  });
});

describe("fetch through the app", () => {
  async function open(url: string, init?: RequestInit, id = 7) {
    const res = window.fetch(url, init);
    await flush();
    const call = lastCall("android:httpStream");
    answer(call.callId, { id, status: 200, headers: {} });
    return { res: await res, call };
  }

  it("sends a Request's own method and body", async () => {
    const req = new Request("https://accounts.brawlonline.net/x", {
      method: "POST",
      body: "hello",
    });
    const res = window.fetch(req);
    await new Promise((resolve) => setTimeout(resolve, 20));
    const call = lastCall("android:httpStream");
    expect(call.payload.method).toBe("POST");
    expect(call.payload.bodyBase64).toBe(btoa("hello"));
    answer(call.callId, { id: 1, status: 204, headers: {} });
    expect((await res).status).toBe(204);
  });

  it("a lowercase head gets no body", async () => {
    const { res, call } = await open("https://accounts.brawlonline.net/h", { method: "head" }, 2);
    expect(call.payload.method).toBe("HEAD");
    expect(res.body).toBeNull();
  });

  it("forgets chunks the app sends after an answer was cancelled", async () => {
    const { res } = await open("https://social.brawlonline.net/stream", undefined, 11);
    await res.body!.cancel();
    expect(lastCall("android:httpAbort").payload).toEqual({ id: 11 });
    stream(11, { chunk: btoa("late") });
    stream(11, { end: true });
    expect(shim.streamBacklog()).toBe(0);
  });

  it("closes an HTTP answer that comes after its deadline", async () => {
    vi.useFakeTimers();
    const res = window.fetch("https://accounts.brawlonline.net/slow", {
      method: "POST",
      body: "{}",
    });
    res.catch(() => undefined);
    await vi.advanceTimersByTimeAsync(0);
    const call = lastCall("android:httpStream");
    await vi.advanceTimersByTimeAsync(31_000);
    await expect(res).rejects.toThrow("did not answer");
    answer(call.callId, { id: 21, status: 200, headers: {} });
    expect(lastCall("android:httpAbort").payload).toEqual({ id: 21 });
    stream(21, { chunk: btoa("x") });
    expect(shim.streamBacklog()).toBe(0);
  });

  it("still hands over chunks that come before the answer", async () => {
    const res = window.fetch("https://accounts.brawlonline.net/early");
    await flush();
    const call = lastCall("android:httpStream");
    stream(31, { chunk: btoa("ab") });
    stream(31, { end: true });
    expect(shim.streamBacklog()).toBe(1);
    answer(call.callId, { id: 31, status: 200, headers: {} });
    expect(await (await res).text()).toBe("ab");
    expect(shim.streamBacklog()).toBe(0);
  });

  it("takes several streams' pieces in one batch, in order", async () => {
    const a = await open("https://accounts.brawlonline.net/a", undefined, 41);
    const b = await open("https://accounts.brawlonline.net/b", undefined, 42);
    bridge().streams([
      [41, btoa("he")],
      [42, btoa("wo")],
      [41, btoa("llo")],
      [41, null, 1],
      [42, null, 0, "reset"],
    ]);
    expect(await a.res.text()).toBe("hello");
    await expect(b.res.text()).rejects.toThrow("network error: reset");
  });

  it("holds batched pieces that come before the answer", async () => {
    const res = window.fetch("https://accounts.brawlonline.net/early-batch");
    await flush();
    const call = lastCall("android:httpStream");
    bridge().streams([
      [43, btoa("x")],
      [43, null, 1],
    ]);
    answer(call.callId, { id: 43, status: 200, headers: {} });
    expect(await (await res).text()).toBe("x");
  });
});
