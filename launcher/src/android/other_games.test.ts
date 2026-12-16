import fs from "fs";
import os from "os";
import path from "path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const calls: Array<[string, unknown]> = [];
let picked: Record<string, unknown> = {};
let root = "";

vi.mock("./electron_shim", () => ({
  callApp: vi.fn(async (name: string, args: unknown) => {
    calls.push([name, args]);
    return name === "android:pickDisc" ? picked : {};
  }),
}));
vi.mock("./game", () => ({ appPaths: () => ({ launcher: root }) }));

describe("a phone's Add game", () => {
  beforeEach(() => {
    root = fs.mkdtempSync(path.join(os.tmpdir(), "other-games-"));
    calls.length = 0;
    vi.resetModules();
  });
  afterEach(() => fs.rmSync(root, { recursive: true, force: true }));

  it("says to extract a zipped game, and lets the file go", async () => {
    const { addOtherGame } = await import("./other_games");
    picked = { canceled: false, uri: "content://a/b.zip", fileName: "Brawl.zip" };
    await expect(addOtherGame()).rejects.toThrow(/compressed file\. Extract it first/);
    expect(calls).toContainEqual(["android:forgetDisc", { uri: "content://a/b.zip" }]);
  });

  it("still says a file that isn't a disc isn't one", async () => {
    const { addOtherGame } = await import("./other_games");
    picked = { canceled: false, uri: "content://a/b.mp4", fileName: "clip.mp4" };
    await expect(addOtherGame()).rejects.toThrow(/isn't a GameCube or Wii disc image/);
  });

  it("adds a disc once, the same game the second time", async () => {
    const { addOtherGame } = await import("./other_games");
    picked = { canceled: false, uri: "content://a/brawl.iso", fileName: "Brawl.iso", gameId: "RSBE01", title: "Brawl" };
    const first = await addOtherGame();
    const again = await addOtherGame();
    expect(first?.name).toBe("Brawl");
    expect(again?.id).toBe(first?.id);
  });

  it("a back-out adds nothing", async () => {
    const { addOtherGame, otherGames } = await import("./other_games");
    picked = { canceled: true };
    expect(await addOtherGame()).toBeNull();
    expect(await otherGames()).toEqual([]);
  });
});

describe("an added game's Play", () => {
  beforeEach(() => {
    root = fs.mkdtempSync(path.join(os.tmpdir(), "other-games-"));
    vi.resetModules();
  });
  afterEach(() => fs.rmSync(root, { recursive: true, force: true }));

  it("says the app's reason, or that the file is gone", async () => {
    const shim = await import("./electron_shim");
    const { addOtherGame, otherGameProblem } = await import("./other_games");
    picked = { canceled: false, uri: "content://a/brawl.iso", fileName: "Brawl.iso" };
    const game = (await addOtherGame())!;
    const call = vi.mocked(shim.callApp);
    call.mockResolvedValueOnce({ ok: true });
    expect(await otherGameProblem(game.id)).toBeNull();
    call.mockResolvedValueOnce({ ok: false, why: "That file isn't on your phone" });
    expect(await otherGameProblem(game.id)).toBe("That file isn't on your phone");
    call.mockResolvedValueOnce({ ok: false });
    expect(await otherGameProblem(game.id)).toMatch(/can't be opened any more/);
    expect(await otherGameProblem("phone:nope")).toMatch(/can't be opened any more/);
  });
});
