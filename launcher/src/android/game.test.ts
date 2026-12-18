// @vitest-environment jsdom
// game.test.ts - gameRunning's kept answer, and fs.promises' asynchronous path for large data (modules/fs.ts).
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

let running = false;
let runningAsks = 0;
const syncCalls: { name: string; payload: any }[] = [];
const invokes: { callId: number; name: string; payload: any }[] = [];
let game: typeof import("./game");
let shim: typeof import("./electron_shim");
let fs: typeof import("./modules/fs");

const answer = (callId: number, result: unknown) =>
  window.__androidBridge!.resolve(callId, JSON.stringify({ result, payloadHash: "" }));
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

beforeAll(async () => {
  (window as any).AndroidLauncherBridge = {
    invoke: (callId: number, name: string, payloadJson: string) =>
      invokes.push({ callId, name, payload: JSON.parse(payloadJson) }),
    send: () => undefined,
    sendSync: (name: string, payloadJson: string) => {
      if (name === "android:gameRunning") {
        runningAsks++;
        return String(running);
      }
      syncCalls.push({ name, payload: JSON.parse(payloadJson) });
      return JSON.stringify({ ok: true, data: "" });
    },
    shell: () => undefined,
  };
  shim = await import("./electron_shim");
  game = await import("./game");
  fs = await import("./modules/fs");
});
beforeEach(() => {
  vi.useRealTimers();
  game.forgetGameRunning();
  running = false;
  runningAsks = 0;
  syncCalls.length = 0;
  invokes.length = 0;
});

describe("gameRunning", () => {
  it("asks the app once a second at most", () => {
    vi.useFakeTimers();
    expect(game.gameRunning()).toBe(false);
    expect(game.gameRunning()).toBe(false);
    expect(runningAsks).toBe(1);
    vi.advanceTimersByTime(1001);
    running = true;
    expect(game.gameRunning()).toBe(true);
    expect(runningAsks).toBe(2);
  });

  it("asks again after a game is started or closed", () => {
    expect(game.gameRunning()).toBe(false);
    running = true;
    void shim.callApp("android:playDisc", {}).catch(() => undefined);
    expect(game.gameRunning()).toBe(true);
    expect(runningAsks).toBe(2);
  });

  it("asks again after the app's game event", () => {
    expect(game.gameRunning()).toBe(false);
    running = true;
    window.__androidBridge!.emit("dolphin_dolphinEvent", JSON.stringify({ type: "CLOSED" }));
    expect(game.gameRunning()).toBe(true);
  });
});

describe("fs.promises", () => {
  it("writes small data at once, synchronously", async () => {
    await fs.promises.writeFile("/f/small", "hi");
    expect(syncCalls.map((c) => c.payload.op)).toEqual(["write"]);
    expect(invokes).toHaveLength(0);
  });

  it("writes large data through the app's asynchronous call, and later calls wait behind it", async () => {
    const big = new Uint8Array(70 * 1024);
    const w = fs.promises.writeFile("/f/big", big);
    const a = fs.promises.appendFile("/f/big", "tail");
    await flush();
    // The small append came while the write was under way: it goes the same way, after it (the app runs these one at a
    // time, in order), not synchronously ahead of it.
    expect(syncCalls).toHaveLength(0);
    expect(invokes.map((c) => [c.name, c.payload.op])).toEqual([
      ["android:fsAsync", "write"],
      ["android:fsAsync", "append"],
    ]);
    answer(invokes[0].callId, { ok: true });
    answer(invokes[1].callId, { ok: true });
    await w;
    await a;
    // Nothing under way any more: a small write is synchronous again.
    await fs.promises.writeFile("/f/small2", "x");
    expect(syncCalls.map((c) => c.payload.op)).toEqual(["write"]);
  });

  it("reads a binary file asynchronously and a text file at once", async () => {
    const r = fs.promises.readFile("/f/replay.brep");
    await flush();
    expect(invokes.map((c) => [c.name, c.payload.op, c.payload.binary])).toEqual([["android:fsAsync", "read", true]]);
    answer(invokes[0].callId, { ok: true, data: btoa("abc") });
    expect(Buffer.from(await r).toString()).toBe("abc");
    await fs.promises.readFile("/f/settings.json", "utf8");
    expect(syncCalls.map((c) => c.payload.op)).toEqual(["read"]);
  });

  it("an error from the app is fs's error", async () => {
    const r = fs.promises.readFile("/f/missing");
    await flush();
    answer(invokes[0].callId, { ok: false, code: "ENOENT", error: "no such file" });
    await expect(r).rejects.toMatchObject({ code: "ENOENT" });
  });
});
