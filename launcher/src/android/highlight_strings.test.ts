import fs from "fs";
import os from "os";
import path from "path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { HighlightStringsFound, ReplayHighlights } from "../replays/highlights/types";
import type { FoundString, ReplayStrings } from "./highlight_strings";
import { searchStrings, starredStrings, StringsFilter } from "./highlight_strings";

// The desktop's own test of its search (src-tauri/crates/replays/tests/strings.rs), over the phone's.

/** A string that starts at `start`: 3 moves, 25%, from 10%, clean, no KO. */
const string = (
  attacker: number,
  start: number,
  change: Partial<FoundString> & { kill?: boolean } = {},
): FoundString => {
  const { kill = false, ...rest } = change;
  return {
    highlight: {
      kind: "highlight",
      attackerPort: attacker,
      victimPort: 3 - attacker,
      firstHitFrame: start + 90,
      startFrame: start,
      endFrame: start + 300,
      kill,
      score: start / 100,
    },
    moves: 3,
    moveKinds: 3,
    damage: 25,
    startPercent: 10,
    densestMoves1s: 2,
    inputsPerS: 6,
    whiffs: 0,
    ...rest,
  };
};

const player = (port: number, teamId: number | null = null) => ({
  port,
  displayName: `p${port}`,
  connectCode: "",
  characterId: 0,
  costume: 0,
  teamId,
});

/** A game port 1 recorded. */
const game = (date: string, strings: FoundString[], more: Partial<ReplayHighlights> = {}): ReplayStrings => ({
  size: 5,
  mtime: 6,
  date,
  game: {
    detectorVersion: 7,
    players: [player(1), player(2)],
    recorderPort: 1,
    isTeams: false,
    stageId: 2,
    highlights: [],
    clips: [],
    ...more,
  } as ReplayHighlights,
  strings,
});

const starts = (found: HighlightStringsFound) =>
  found.games.flatMap((g) => g.highlights.highlights.map((h) => h.startFrame));

const KNOWN = new Map([
  [
    "old.brep",
    game("2026-10-01T00:00:00.000Z", [
      string(1, 100, { kill: true }),
      string(2, 200, { moves: 6, startPercent: 0.4, whiffs: 2 }),
    ]),
  ],
  [
    "new.brep",
    game("2026-10-02T00:00:00.000Z", [
      string(1, 400, { damage: 60, densestMoves1s: 5, inputsPerS: 14.5, moveKinds: 2 }),
    ]),
  ],
]);

describe("the Highlights tab's filter", () => {
  it("finds the strings that fit", () => {
    const find = (criteria: object) => starts(searchStrings(KNOWN, { criteria, whose: "all", order: "newest" }));
    expect(find({})).toEqual([400, 100, 200]);
    expect(find({ kill: true })).toEqual([100]);
    expect(find({ minMoves: 4 })).toEqual([200]);
    expect(find({ minDamage: 60 })).toEqual([400]);
    expect(find({ maxStartPercent: 0 })).toEqual([200]);
    expect(find({ maxStartPercent: 10 })).toEqual([400, 100, 200]);
    expect(find({ minMovesInSecond: 4 })).toEqual([400]);
    expect(find({ minInputsPerSecond: 14 })).toEqual([400]);
    expect(find({ minDifferentMoves: 3 })).toEqual([100, 200]);
    expect(find({ maxMissed: 0 })).toEqual([400, 100]);
    expect(find({ maxMissed: 0, kill: true })).toEqual([100]);
  });

  it("tells whose they are, in the order asked, and the starred ones", () => {
    const of = (whose: "all" | "mine" | "opponents", order: "newest" | "best") =>
      starts(searchStrings(KNOWN, { criteria: {}, whose, order }));
    expect(of("mine", "newest")).toEqual([400, 100]);
    expect(of("opponents", "newest")).toEqual([200]);
    expect(of("all", "best")).toEqual([400, 200, 100]);
    // A teammate's is neither.
    const teams = game("", [string(1, 1), string(2, 2), string(3, 3)], {
      isTeams: true,
      players: [player(1, 0), player(2, 0), player(3, 1)],
    });
    const team = (whose: "mine" | "opponents") =>
      starts(searchStrings(new Map([["t.brep", teams]]), { criteria: {}, whose, order: "newest" }));
    expect([team("mine"), team("opponents")]).toEqual([[1], [3]]);

    const found = starredStrings(KNOWN, [
      { path: "old.brep", startFrame: 200 },
      { path: "new.brep", startFrame: 1 },
      { path: "gone.brep", startFrame: 500 },
    ]);
    expect(starts(found)).toEqual([200]);
    expect(found.games[0]).toMatchObject({
      path: "old.brep",
      date: "2026-10-01T00:00:00.000Z",
      highlights: { stageId: 2 },
    });
  });

  it("says when more fit than it answers", () => {
    const search = { criteria: {}, whose: "all", order: "newest" } as const;
    expect(searchStrings(KNOWN, search, 2)).toMatchObject({ capped: true });
    expect(starts(searchStrings(KNOWN, search, 2))).toEqual([400, 100]);
    expect(searchStrings(KNOWN, search, 3).capped).toBe(false);
  });

  describe("looking through the replays", () => {
    let dir: string;
    beforeEach(async () => {
      dir = await fs.promises.mkdtemp(path.join(os.tmpdir(), "highlight-strings-"));
    });
    afterEach(async () => {
      await fs.promises.rm(dir, { recursive: true, force: true });
    });

    it("looks at each once, newest first, also one it can't read, and forgets a deleted one", async () => {
      const looked: string[] = [];
      const emit = vi.fn();
      const files = ["a.brep", "b.brep"].map((name) => path.join(dir, name));
      await Promise.all(files.map((file) => fs.promises.writeFile(file, "not a replay")));
      let there = files;
      const filter = () =>
        new StringsFilter({
          file: () => path.join(dir, "strings.json"),
          replays: async () => there,
          date: async (file) => {
            looked.push(path.basename(file));
            return file === files[0] ? "2026-01-01" : "2026-01-02";
          },
          inTurn: (run) => run(),
          emit,
          pauseMs: 0,
        });
      const first = filter();
      expect(await first.start()).toEqual({ done: 0, total: 2 });
      await vi.waitFor(() => expect(emit.mock.calls).toEqual([[{ done: 1, total: 2 }], [{ done: 2, total: 2 }]]));
      expect(looked).toEqual(["a.brep", "b.brep"]);
      expect(await first.start()).toEqual({ done: 2, total: 2 });

      // Changed since: looked at again. Deleted: not counted.
      await fs.promises.writeFile(files[1], "still not a replay");
      there = [files[1]];
      expect(await first.start()).toEqual({ done: 0, total: 1 });
      await vi.waitFor(() => expect(emit).toHaveBeenLastCalledWith({ done: 1, total: 1 }));
      expect(await first.search({ criteria: {}, whose: "all", order: "newest" })).toEqual({ games: [], capped: false });

      // Kept for the next start of the app.
      await vi.waitFor(() => expect(fs.existsSync(path.join(dir, "strings.json"))).toBe(true), { timeout: 8000 });
      expect(await filter().start()).toEqual({ done: 1, total: 1 });
    }, 15_000);
  });
});
