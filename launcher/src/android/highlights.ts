// highlights.ts - Replays > Highlights and a replay's highlights on Android (ANDROID.md). The desktop finds them in a
// worker thread and keeps them in its SQLite cache (replays/highlights/highlight_service.ts); here the same detector
// (replays/highlights/analyze_replay.ts) runs in the page, one replay at a time with a pause between two, and what it
// found is kept in a JSON file in the launcher's folder, by the replay's path, size and time, the detector's version
// and what was looked for. Playing them is the app's playback (game.ts), as the desktop's playHighlights asks its
// playback Dolphin. Saving them as videos is the app's Dolphin rendering them, as the desktop's render Dolphin (below).
import { clipButtonsAt } from "../common/clip_hotkey";
import { clipResolution } from "../common/clip_resolution";
import {
  ipc_cancelRender,
  ipc_dolphinEvent,
  ipc_getRenderJobs,
  ipc_playHighlights,
  ipc_renderHighlights,
} from "../dolphin/ipc";
import type { RenderJob } from "../dolphin/render_queue";
import { RenderQueue } from "../dolphin/render_queue";
import { ROOM_WATCH_FOLDER } from "../dolphin/room_watch_files";
import { DolphinEventType } from "../dolphin/types";
import type { AnalyzeOptions } from "../replays/highlights/analyze_replay";
import { analyzeReplay } from "../replays/highlights/analyze_replay";
import { DETECTOR_VERSION } from "../replays/highlights/detect_highlights";
import { ManualClips } from "../replays/highlights/manual_clips";
import { matchFrames } from "../replays/highlights/match_frames";
import type { GameHighlights, HighlightPlayItem, ReplayHighlights } from "../replays/highlights/types";
import {
  ipc_allHighlightsEvent,
  ipc_findHighlightStrings,
  ipc_getAllHighlights,
  ipc_getReplayHighlights,
  ipc_highlightStringsEvent,
  ipc_searchHighlightStrings,
  ipc_starredHighlightStrings,
} from "../replays/ipc";
import { readReplayHeader } from "../replays/replay_format";
import { callApp, ipcRenderer } from "./electron_shim";
import { appPaths, playback } from "./game";
import { StringsFilter } from "./highlight_strings";
import { readFile, rename, stat, writeFile } from "./modules/fs";
import { replayFiles } from "./replays";

/** A pause between two replays looked at in the background (the page's one thread draws the launcher too). */
const BETWEEN_REPLAYS_MS = 80;
const SAVE_AFTER_MS = 2000;

type Cached = { size: number; mtime: number; version: number; mode: string; result: ReplayHighlights };

function settings(): any {
  return ipcRenderer.sendSync("getAppSettingsSync")?.settings ?? {};
}

function replayFolders(): string[] {
  const s = settings();
  return [s.rootSlpPath, ...(s.extraSlpPaths ?? [])].filter(Boolean);
}

/** What to look for in a replay, as the desktop's HighlightService.options. */
async function optionsFor(file: string, mtime: number): Promise<AnalyzeOptions | null> {
  const s = settings();
  const detect = !s.disableHighlightDetection;
  const clips = !!s.clipOnLrz;
  if (!detect && !clips) return null;
  const options: AnalyzeOptions = { highlights: detect, clips, clipPlayers: "local" };
  const hotkeys = s.clipHotkeys ?? [];
  if (clips && hotkeys.length > 0) {
    const start = await readReplayHeader(file).then(
      (h) => (h.meta.startTime ? Date.parse(h.meta.startTime) : null),
      () => null,
    );
    options.clipButtons = clipButtonsAt(hotkeys, start ?? mtime);
  }
  return options;
}

// --- the cache --------------------------------------------------------------------------------------------------------
let cache: Map<string, Cached> | null = null;
let saveTimer: ReturnType<typeof setTimeout> | null = null;

const cacheFile = () => `${appPaths().launcher}/highlights.json`;

async function loadCache(): Promise<Map<string, Cached>> {
  if (!cache) {
    cache = new Map();
    try {
      const saved = JSON.parse(await readFile(cacheFile(), "utf8"));
      for (const [file, entry] of Object.entries(saved.entries ?? {})) cache.set(file, entry as Cached);
    } catch {
      // none yet, or unreadable: found again
    }
  }
  return cache;
}

function saveSoon() {
  if (saveTimer) return;
  saveTimer = setTimeout(() => {
    saveTimer = null;
    const entries = Object.fromEntries(cache ?? []);
    const tmp = `${cacheFile()}.tmp`;
    void writeFile(tmp, JSON.stringify({ v: 1, entries }))
      .then(() => rename(tmp, cacheFile()))
      .catch((err) => console.warn("[android] highlights cache:", err));
  }, SAVE_AFTER_MS);
}

/** What is known of `file` as it is now, or null (not looked at yet, or detection is off). */
async function cached(file: string): Promise<ReplayHighlights | null> {
  try {
    const { size, mtimeMs } = await stat(file);
    const mtime = Math.floor(mtimeMs);
    const options = await optionsFor(file, mtime);
    if (!options) return null;
    const hit = (await loadCache()).get(file);
    return hit && hit.size === size && hit.mtime === mtime && hit.version === DETECTOR_VERSION && hit.mode === JSON.stringify(options)
      ? hit.result
      : null;
  } catch {
    return null;
  }
}

const empty = (): ReplayHighlights => ({ detectorVersion: DETECTOR_VERSION, players: [], isTeams: false, highlights: [], clips: [] });

let queue: Promise<unknown> = Promise.resolve();

/** One replay is looked at at a time. */
function inTurn<T>(run: () => Promise<T>): Promise<T> {
  const next = queue.then(run, run);
  queue = next.catch(() => undefined);
  return next;
}

/** `file`'s highlights: from the cache, else found now (one replay at a time) and kept. */
function getHighlights(file: string): Promise<ReplayHighlights> {
  const run = async () => {
    const hit = await cached(file);
    if (hit) return hit;
    const { size, mtimeMs } = await stat(file);
    const mtime = Math.floor(mtimeMs);
    const options = await optionsFor(file, mtime);
    if (!options) return empty();
    let result: ReplayHighlights;
    const t0 = Date.now();
    try {
      result = await analyzeReplay(file, options);
    } catch (err) {
      // An older replay (no fighter memory) or a damaged one: nothing to list, and not asked again.
      result = { ...empty(), error: err instanceof Error ? err.message : String(err) };
    }
    console.info(`[android] ${result.highlights.length} highlights, ${result.clips.length} clips in ${Date.now() - t0} ms: ${file}`);
    (await loadCache()).set(file, { size, mtime, version: DETECTOR_VERSION, mode: JSON.stringify(options), result });
    saveSoon();
    return result;
  };
  return inTurn(run);
}

/** When the game was played: from our replays' names ("2026-10-20 1635 ..."), else the file's time. */
async function replayDate(file: string): Promise<string> {
  const m = /^(\d{4})-(\d{2})-(\d{2}) (\d{2})(\d{2})/.exec(file.slice(file.lastIndexOf("/") + 1));
  if (m) return new Date(+m[1], +m[2] - 1, +m[3], +m[4], +m[5]).toISOString();
  try {
    return new Date((await stat(file)).mtimeMs).toISOString();
  } catch {
    return new Date(0).toISOString();
  }
}

const allReplays = async () => [
  ...new Set((await Promise.all(replayFolders().map((f) => replayFiles(f)))).flat()),
];

const hasAny = (h: ReplayHighlights) => !h.error && (h.highlights.length > 0 || h.clips.length > 0);

// --- Replays > Highlights (the desktop's all_highlights.ts) -------------------------------------------------------------
let generation = 0;

async function fill(gen: number, files: string[], total: number) {
  const done0 = total - files.length;
  for (let i = 0; i < files.length; i++) {
    if (gen !== generation) return;
    let game: GameHighlights | undefined;
    try {
      const highlights = await getHighlights(files[i]);
      if (hasAny(highlights)) game = { path: files[i], date: await replayDate(files[i]), highlights };
    } catch (err) {
      console.warn(`[android] highlights of ${files[i]}:`, err);
    }
    if (gen !== generation) return;
    void ipc_allHighlightsEvent.main!.trigger({ game, done: done0 + i + 1, total });
    await new Promise((resolve) => setTimeout(resolve, BETWEEN_REPLAYS_MS));
  }
}

ipc_getAllHighlights.main!.handle(async () => {
  const gen = ++generation;
  const files = await allReplays();
  const games: GameHighlights[] = [];
  const pending: string[] = [];
  for (const file of files) {
    const highlights = await cached(file);
    if (!highlights) pending.push(file);
    else if (hasAny(highlights)) games.push({ path: file, date: await replayDate(file), highlights });
  }
  const s = settings();
  if (pending.length && (!s.disableHighlightDetection || s.clipOnLrz)) void fill(gen, pending, files.length);
  return { games, pending: pending.length, total: files.length };
});

ipc_getReplayHighlights.main!.handle(async ({ filePath }) => getHighlights(filePath));

// The filter's strings of hits (highlight_strings.ts).
const filter = new StringsFilter({
  file: () => `${appPaths().launcher}/highlight-strings.json`,
  replays: allReplays,
  date: replayDate,
  inTurn,
  emit: (progress) => void ipc_highlightStringsEvent.main!.trigger(progress),
  pauseMs: BETWEEN_REPLAYS_MS,
});
ipc_findHighlightStrings.main!.handle(async () => filter.start());
ipc_searchHighlightStrings.main!.handle(async (search) => filter.search(search));
ipc_starredHighlightStrings.main!.handle(async ({ starred }) => filter.starred(starred));

// Playing them: the app's playback, as the desktop's playback Dolphin (its seek bar's stars and the list's place too).
ipc_playHighlights.main!.handle(async ({ items, commandId, list, updateOnly }) => {
  if (updateOnly && !playback.isOpen()) return { status: "playing" as const, release: null, skipped: 0 };
  await playback.launch({ mode: "highlights", queue: items, commandId, marks: list?.marks, nav: list?.nav } as any);
  return { status: "playing" as const, release: null, skipped: 0 };
});

// Saving them as videos: as on the desktop (dolphin/setup.ts renderHighlights, render_queue.ts), the app's
// Dolphin renders them through the comm file's `render` mode (its ClipRecorder, with the phone's encoders:
// ClipEncoderAndroid.cpp): only the clips, frame-exact, with the game's sound, at Settings > Clips' size. The file is
// written in the launcher's folder, then the app moves it to Movies/Brawl Online (android:saveVideo). The phone plays
// the launcher's own Project+ release, so a request is never split by release.
let renderQueue: RenderQueue | null = null;
let renderOwnsPlayback = false;

function renders(): RenderQueue {
  if (!renderQueue) {
    renderQueue = new RenderQueue({
      launch: async () => {
        // A replay or a spectated game open in the game: closed first (a render is Dolphin's).
        if (playback.isOpen() && !renderOwnsPlayback) {
          playback.close();
          for (let i = 0; i < 40 && playback.isOpen(); i++) await new Promise((resolve) => setTimeout(resolve, 100));
        }
        renderOwnsPlayback = false;
        return {
          play: async (comm) => {
            renderOwnsPlayback = true;
            const starting = !playback.isOpen();
            await playback.launch(comm, true);
            // The app starts Dolphin's screen and returns: it counts as open once its process is up (a few seconds),
            // and render_queue.ts gives up on a Dolphin that isn't (bug report #756).
            for (let i = 0; starting && i < 200 && !playback.isOpen(); i++) {
              await new Promise((resolve) => setTimeout(resolve, 100));
            }
          },
          readStatus: () => playback.status(),
          isOpen: () => playback.isOpen(),
          close: async () => {
            if (renderOwnsPlayback) playback.close();
            renderOwnsPlayback = false;
          },
        };
      },
      folder: () => `${appPaths().launcher}/videos`,
      emit: (job) => {
        if (job.state === "done" && job.output) {
          // Into Movies/Brawl Online; the job then points there.
          const output = job.output;
          void callApp("android:saveVideo", { path: output, name: job.name })
            .then(() =>
              ipc_dolphinEvent.main!.trigger({ type: DolphinEventType.RENDER_PROGRESS, job: { ...job, output: null } }),
            )
            .catch((err) => {
              console.warn("[android] saving the video:", err);
              void ipc_dolphinEvent.main!.trigger({ type: DolphinEventType.RENDER_PROGRESS, job });
            });
          return;
        }
        void ipc_dolphinEvent.main!.trigger({ type: DolphinEventType.RENDER_PROGRESS, job });
      },
    });
  }
  return renderQueue;
}

ipc_renderHighlights.main!.handle(async ({ request }) => {
  const { names, music, combo, wholeMatch } = request;
  const items = wholeMatch ? await Promise.all(request.items.map((i) => matchFrames(i.path))) : request.items;
  if (!items.length) return { status: "queued" as const, jobs: [] };
  const resolution = clipResolution(settings().clipResolution);
  const job = (name: string, list: HighlightPlayItem[]): RenderJob => ({
    name,
    music,
    playAnyway: false,
    resolution,
    pieces: [{ release: null, items: list }],
    wholeMatch,
  });
  // A combo movie: one file, the clips in the order given (on a phone, the order they were ticked); else one each.
  const jobs = combo ? [job(names[0], items)] : items.map((item, i) => job(names[i] ?? names[0], [item]));
  return { status: "queued" as const, jobs: renders().add(jobs) };
});

ipc_cancelRender.main!.handle(async ({ jobId }) => {
  await renders().cancel(jobId);
  return { success: true };
});

ipc_getRenderJobs.main!.handle(async () => ({ jobs: renders().jobs() }));

// The seek bar's Clip, then "Save as highlight": as on the desktop (replays/setup.ts), the game lists the
// clip in its status (`savedClips`) and it is kept in the settings: Replays > Highlights > Manual Clips. The status
// is read while a playback is open.
const CLIP_STATUS_MS = 1500;
const manualClips = new ManualClips({
  clips: () => settings().manualClips ?? [],
  save: (clips) => window.launcher.settings.updateSettings([{ key: "manualClips", value: clips }]),
  spectateDir: () => `${appPaths().data}/User/Spectate`,
  roomWatchDir: () => `${appPaths().online}/${ROOM_WATCH_FOLDER}`,
  replayDir: () => settings().rootSlpPath || appPaths().replays,
});
setInterval(() => {
  if (!playback.isOpen()) {
    return;
  }
  void playback
    .status()
    .then((status) => status && manualClips.onStatus(status))
    .catch((err) => console.warn("[android] playback status:", err));
}, CLIP_STATUS_MS);
