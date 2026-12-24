// highlight_strings.ts - the Highlights tab's filter on Android: every string of hits of the replays with its numbers,
// found in the background the first time the filter is used, one replay at a time, newest first, and searched as they
// are. The desktop's are in its SQLite cache (the replays crate's highlights/strings.rs and string_search.rs, which
// this follows); here they are in a JSON file beside the highlights' (highlights.ts).
import { readFile, rename, stat, writeFile } from "fs/promises";

import { analyzeTimeline, formsDuring, POST_FRAMES, PRE_FRAMES } from "../replays/highlights/analyze_replay";
import { DETECTOR_VERSION, findConversions } from "../replays/highlights/detect_highlights";
import type { Timeline } from "../replays/highlights/replay_frames";
import { readTimeline } from "../replays/highlights/replay_frames";
import type {
  GameHighlights,
  HighlightCriteria,
  HighlightStringSearch,
  HighlightStringsFound,
  HighlightStringsProgress,
  ReplayHighlight,
  ReplayHighlights,
} from "../replays/highlights/types";

/** Bumped whenever what is kept of a string, or how strings are found, changes: the replays are read again. */
export const STRINGS_VERSION = 1;
/** A search answers at most this many strings, the first in its order. */
export const MOST_FOUND = 20_000;

/** A string and what the detector measured of it. */
export type FoundString = {
  highlight: ReplayHighlight;
  moves: number;
  moveKinds: number;
  damage: number;
  startPercent: number;
  densestMoves1s: number;
  inputsPerS: number;
  whiffs: number;
};

/** A replay's strings, with what a row of the list shows of the game (`game`: without the lists). */
export type ReplayStrings = {
  size: number;
  mtime: number;
  date: string;
  game: ReplayHighlights;
  strings: FoundString[];
};

export function stringsOf(t: Timeline): FoundString[] {
  const last = t.frames - 1;
  return findConversions(t)
    .map((c) => {
      const first = c.hits[0].frame;
      const forms = formsDuring(t, first, c.endFrame);
      const highlight: ReplayHighlight = {
        kind: "highlight",
        attackerPort: t.players[c.attacker].port,
        victimPort: t.players[c.victim].port,
        firstHitFrame: t.firstFrame + first,
        startFrame: t.firstFrame + Math.max(first - PRE_FRAMES, 1),
        endFrame: t.firstFrame + Math.min(c.endFrame + POST_FRAMES, last),
        kill: c.kill,
        ...(forms.length ? { forms } : {}),
        score: Math.round(c.score * 100) / 100,
      };
      return {
        highlight,
        moves: c.moves,
        moveKinds: c.moveKinds,
        damage: c.damage,
        startPercent: c.startPercent,
        densestMoves1s: c.densestMoves1s,
        inputsPerS: c.attackerInputsPerS,
        whiffs: c.whiffs,
      };
    })
    .filter((s) => [s.damage, s.startPercent, s.inputsPerS, s.highlight.score].every(Number.isFinite)); // (a damaged replay's)
}

/** Whose string it is: the recorder's, an opponent's of theirs, or neither (a teammate's; a replay that doesn't say). */
function whose(game: ReplayHighlights, attacker: number): "mine" | "opponents" | null {
  const me = game.recorderPort;
  if (me === undefined || me === null) {
    return null;
  }
  if (attacker === me) {
    return "mine";
  }
  const team = (port: number) => game.players.find((p) => p.port === port)?.teamId ?? null;
  return game.isTeams && team(attacker) !== null && team(attacker) === team(me) ? null : "opponents";
}

const atLeast = (value: number, limit: number | undefined | null) =>
  limit === undefined || limit === null || value >= limit;
const under = (value: number, limit: number | undefined | null) =>
  limit === undefined || limit === null || value < limit;

export const fits = (s: FoundString, c: HighlightCriteria): boolean =>
  (!c.kill || s.highlight.kill) &&
  atLeast(s.moves, c.minMoves) &&
  atLeast(s.damage, c.minDamage) &&
  // (The damage shown is whole: 0% is anything under 1.)
  under(
    s.startPercent,
    c.maxStartPercent === undefined || c.maxStartPercent === null ? undefined : c.maxStartPercent + 1,
  ) &&
  atLeast(s.densestMoves1s, c.minMovesInSecond) &&
  atLeast(s.inputsPerS, c.minInputsPerSecond) &&
  atLeast(s.moveKinds, c.minDifferentMoves) &&
  under(s.whiffs, c.maxMissed === undefined || c.maxMissed === null ? undefined : c.maxMissed + 1);

type Row = { path: string; of: ReplayStrings; s: FoundString };

/** The rows by their games, in the order the games first come. */
function byGame(rows: Row[]): GameHighlights[] {
  const games = new Map<string, GameHighlights>();
  for (const { path, of, s } of rows) {
    let game = games.get(path);
    if (!game) {
      game = { path, date: of.date, highlights: { ...of.game, highlights: [], clips: [] } };
      games.set(path, game);
    }
    game.highlights.highlights.push(s.highlight);
  }
  return [...games.values()];
}

/** The strings that fit, by their games. `most`: a test's MOST_FOUND. */
export function searchStrings(
  known: Map<string, ReplayStrings>,
  { criteria, whose: of, order }: HighlightStringSearch,
  most = MOST_FOUND,
): HighlightStringsFound {
  const rows: Row[] = [];
  for (const [path, replay] of known) {
    for (const s of replay.strings) {
      if (fits(s, criteria) && (of === "all" || whose(replay.game, s.highlight.attackerPort) === of)) {
        rows.push({ path, of: replay, s });
      }
    }
  }
  const text = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
  const newest = (a: Row, b: Row) =>
    text(b.of.date, a.of.date) || text(a.path, b.path) || a.s.highlight.startFrame - b.s.highlight.startFrame;
  rows.sort(order === "best" ? (a, b) => b.s.highlight.score - a.s.highlight.score || newest(a, b) : newest);
  return { games: byGame(rows.slice(0, most)), capped: rows.length > most };
}

/** The starred strings that are kept here: one the filter found is in no other list. */
export function starredStrings(
  known: Map<string, ReplayStrings>,
  starred: { path: string; startFrame: number }[],
): HighlightStringsFound {
  const rows = starred.flatMap(({ path, startFrame }) => {
    const of = known.get(path);
    return of ? of.strings.filter((s) => s.highlight.startFrame === startFrame).map((s) => ({ path, of, s })) : [];
  });
  return { games: byGame(rows), capped: false };
}

type Deps = {
  /** Where the strings are kept. */
  file: () => string;
  /** Every replay's path. */
  replays: () => Promise<string[]>;
  date: (file: string) => Promise<string>;
  /** Runs one look at a replay at a time (highlights.ts looks at them too). */
  inTurn: <T>(run: () => Promise<T>) => Promise<T>;
  emit: (progress: HighlightStringsProgress) => void;
  pauseMs: number;
};

const SAVE_AFTER_MS = 5000;

export class StringsFilter {
  private known: Map<string, ReplayStrings> | null = null;
  /** Bumped by every start: a running fill stops once a newer one starts. */
  private generation = 0;
  private saveTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(private deps: Deps) {}

  /** Finds the strings of the replays not looked at yet, newest first, and says how far that is as it goes on. */
  async start(): Promise<HighlightStringsProgress> {
    const generation = ++this.generation;
    const known = await this.load();
    const files = await this.deps.replays();
    // A deleted replay's strings are not found.
    const there = new Set(files);
    for (const file of [...known.keys()]) {
      if (!there.has(file)) {
        known.delete(file);
      }
    }
    const pending: { file: string; date: string }[] = [];
    for (const file of files) {
      const kept = known.get(file);
      const now = await sizeAndTime(file);
      if (!kept || (now && (now.size !== kept.size || now.mtime !== kept.mtime))) {
        pending.push({ file, date: await this.deps.date(file) });
      }
    }
    pending.sort((a, b) => (a.date < b.date ? 1 : a.date > b.date ? -1 : 0));
    const progress = { done: files.length - pending.length, total: files.length };
    if (pending.length > 0) {
      void this.fill(generation, pending, progress);
    }
    return progress;
  }

  async search(search: HighlightStringSearch): Promise<HighlightStringsFound> {
    return searchStrings(await this.load(), search);
  }

  async starred(starred: { path: string; startFrame: number }[]): Promise<HighlightStringsFound> {
    return starredStrings(await this.load(), starred);
  }

  private async fill(generation: number, pending: { file: string; date: string }[], from: HighlightStringsProgress) {
    let { done } = from;
    for (const { file, date } of pending) {
      if (generation !== this.generation) {
        return;
      }
      await this.deps
        .inTurn(() => this.look(file, date))
        .catch((err) => console.warn(`[android] strings of ${file}:`, err));
      if (generation !== this.generation) {
        return;
      }
      this.deps.emit({ done: ++done, total: from.total });
      await new Promise((resolve) => setTimeout(resolve, this.deps.pauseMs));
    }
  }

  private async look(file: string, date: string) {
    const now = await sizeAndTime(file);
    if (!now) {
      return;
    }
    let found: Pick<ReplayStrings, "game" | "strings">;
    try {
      const t = await readTimeline(file);
      found = {
        game: analyzeTimeline(t, { highlights: false, clips: false, clipPlayers: "local" }),
        strings: stringsOf(t),
      };
    } catch (err) {
      // An older replay or a damaged one: nothing to find, and not asked again.
      const error = err instanceof Error ? err.message : String(err);
      found = {
        game: { detectorVersion: DETECTOR_VERSION, players: [], isTeams: false, highlights: [], clips: [], error },
        strings: [],
      };
    }
    (await this.load()).set(file, { ...now, date, ...found });
    this.saveSoon();
  }

  private async load(): Promise<Map<string, ReplayStrings>> {
    if (!this.known) {
      const known = new Map<string, ReplayStrings>();
      try {
        const saved = JSON.parse(await readFile(this.deps.file(), "utf8"));
        if (saved.v === STRINGS_VERSION && saved.detector === DETECTOR_VERSION) {
          Object.entries(saved.replays ?? {}).forEach(([file, of]) => known.set(file, of as ReplayStrings));
        }
      } catch {
        // none yet, or unreadable: found again
      }
      this.known ??= known;
    }
    return this.known;
  }

  private saveSoon() {
    this.saveTimer ??= setTimeout(() => {
      this.saveTimer = null;
      const file = this.deps.file();
      const replays = Object.fromEntries(this.known ?? []);
      void writeFile(`${file}.tmp`, JSON.stringify({ v: STRINGS_VERSION, detector: DETECTOR_VERSION, replays }))
        .then(() => rename(`${file}.tmp`, file))
        .catch((err) => console.warn("[android] the highlight strings:", err));
    }, SAVE_AFTER_MS);
  }
}

async function sizeAndTime(file: string): Promise<{ size: number; mtime: number } | null> {
  try {
    const { size, mtimeMs } = await stat(file);
    return { size, mtime: Math.floor(mtimeMs) };
  } catch {
    return null;
  }
}
