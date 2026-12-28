// electron_shim.ts - what the launcher's preload and renderer use of Electron, for the Android app's WebView
// (ANDROID.md). Aliased as `electron` in the Android bundle (.erb/configs/webpack.config.android.ts).
//
// The app gives the page a JavaScript interface, `AndroidLauncherBridge` (EmissaryRecomp's LauncherBridge.java):
//   invoke(callId, name, payloadJson)  an IPC main endpoint (src/utils/ipc.ts); answered later through
//                                      window.__androidBridge.resolve(callId, resultJson) or .reject(callId, message)
//   send(name, payloadJson)            a one-way message (ipcRenderer.send)
//   sendSync(name, payloadJson)        a synchronous one (the preload's bootstrap): returns the JSON answer
//   shell(action, argument)            shell.openExternal / openPath / showItemInFolder
// and calls window.__androidBridge.emit(name, payloadJson) for a main-to-renderer event (webContents.send).

import { androidDefaultSettings, mergeSettings } from "./default_settings";
import { desktopAnswers, desktopBackendOn, fromDesktop, setDesktopBackend, toDesktop } from "./desktop_backend";

type Listener = (event: unknown, ...args: any[]) => void;

type NativeBridge = {
  invoke(callId: number, name: string, payloadJson: string): void;
  send(name: string, payloadJson: string): void;
  sendSync(name: string, payloadJson: string): string;
  shell(action: string, argument: string): void;
};

declare global {
  interface Window {
    AndroidLauncherBridge?: NativeBridge;
    __androidBridge?: {
      resolve(callId: number, resultJson: string): void;
      reject(callId: number, message: string): void;
      emit(name: string, payloadJson: string): void;
      /** An event of the desktop's backend (desktop_backend.ts), its values as the desktop sends them. */
      emitDesktop(name: string, payloadJson: string): void;
      /** HTTP bodies' pieces, several at once: [id, base64] for a piece, [id, null, 1] its end, [id, null, 0, error]. */
      streams(batch: [number, string | null, number?, string?][]): void;
    };
  }
}

const pending = new Map<number, { desktop?: boolean; resolve: (v: any) => void; reject: (e: Error) => void }>();
const listeners = new Map<string, Set<Listener>>();
let nextCallId = 1;

function native(): NativeBridge {
  const bridge = window.AndroidLauncherBridge;
  if (!bridge) {
    throw new Error("AndroidLauncherBridge is missing: the launcher runs only inside the Android app");
  }
  return bridge;
}

// `undefined` survives the trip as the string "__undefined" (src/utils/ipc.ts does the same for payload hashes).
function encode(value: unknown): string {
  return JSON.stringify(value === undefined ? null : value, (_, v) => (v === undefined ? "__undefined" : v));
}
function decode(json: string): any {
  if (!json) return undefined;
  return JSON.parse(json, (_, v) => (v === "__undefined" ? undefined : v));
}

// Calls that ran out of time (appCall), by id: an HTTP answer that still comes is closed (lateAnswer).
const timedOut = new Map<number, string>();

window.__androidBridge = {
  resolve(callId, resultJson) {
    const call = pending.get(callId);
    if (!call) {
      lateAnswer(callId, resultJson);
      return;
    }
    pending.delete(callId);
    call.resolve(call.desktop ? fromDesktop(resultJson) : decode(resultJson));
  },
  reject(callId, message) {
    const call = pending.get(callId);
    if (!call) {
      timedOut.delete(callId);
      return;
    }
    pending.delete(callId);
    call.reject(new Error(message));
  },
  streams(batch) {
    for (const [id, chunk, end, error] of batch) {
      onStreamEvent(
        chunk !== null ? { id, chunk } : error !== undefined ? { id, error } : end ? { id, end: true } : { id },
      );
    }
  },
  emit(name, payloadJson) {
    if (listeners.has(name)) deliver(name, decode(payloadJson));
  },
  emitDesktop(name, payloadJson) {
    // What the app keeps for itself (the characters' icons) is the app's to tell: the desktop's code can't read the
    // phone's disc, and its "no icons" would take away the app's.
    if (!listeners.has(name) || !desktopAnswers(name)) return;
    const payload = fromDesktop(payloadJson);
    deliver(name, desktopEventChanges.get(name)?.(payload) ?? payload);
  },
};

const desktopEventChanges = new Map<string, (payload: any) => unknown>();
/** What the phone adds to an event of the desktop's backend before the pages hear it. */
export function changeDesktopEvent(name: string, change: (payload: any) => unknown): void {
  desktopEventChanges.set(name, change);
}

function deliver(name: string, payload: unknown) {
  for (const listener of Array.from(listeners.get(name) ?? [])) {
    try {
      listener({ sender: null }, payload);
    } catch (err) {
      console.error(`[android] listener for ${name} threw`, err);
    }
  }
}

// Which backend this page has: known before its first call.
setDesktopBackend(
  window.AndroidLauncherBridge && decode(window.AndroidLauncherBridge.sendSync("android:paths", "null"))?.desktopBackend,
);

// Main-process modules running in the page (src/android/main.ts; utils/ipc.ts registers their handlers here).
const localHandlers = new Map<string, (event: unknown, payload: any) => Promise<any>>();

// --- calls to the app ---------------------------------------------------------------------------------------------
// The app answers every call on a worker thread (LauncherBridge.invoke). A handler that never returns (an HTTP answer
// whose headers never come: LauncherHttp has no read timeout) would leave its screen waiting for good, so a call has
// a deadline: 30 s for an HTTP request's status and headers (the body streams after it, without one), 2 minutes for
// the rest, and none for the calls that wait on the player or on a long job (a picker, a download, a game, a song converted).
const HTTP_HEADERS_MS = 30_000;
const DEFAULT_CALL_MS = 120_000;
const UNBOUNDED_CALLS =
  /^(android:(pick|card|copy|save|check|play|logs|modBoot|configure|closeGame)|showOpenDialog|download|emissary_install|getProjectPlus|preparePPlus|runNetwork|gameAssets_extract|launchNetplay|checkForUpdate|checkValidIso|joinRoomInGame|skins_(libraryImport|importLink|listingLook|listingInstall|textureSet|preview)|music_(state|art|import|lastStock|play|install)|stages_(library|look|install|preview))/;

export function callDeadline(name: string): number | null {
  if (name === "android:httpStream") return HTTP_HEADERS_MS;
  return UNBOUNDED_CALLS.test(name) ? null : DEFAULT_CALL_MS;
}

// Endpoints the app has no handler for ("Not available on Android yet (<name>)", LauncherBridge.unhandled), with how
// often each was asked for in this run: window.__androidLauncher.unhandled(), and the bug report's description.
const unhandledCalls = new Map<string, number>();
const UNHANDLED = /^Not available on Android yet \((.+)\)$/;
export function unhandledEndpoints(): { name: string; count: number }[] {
  return Array.from(unhandledCalls, ([name, count]) => ({ name, count })).sort((a, b) => b.count - a.count);
}
function noteUnhandled(message: string) {
  const name = UNHANDLED.exec(message)?.[1];
  if (!name) return;
  const count = (unhandledCalls.get(name) || 0) + 1;
  unhandledCalls.set(name, count);
  if (count === 1) console.warn(`[android] missing endpoint: ${name}`);
}

// Calls that start or close a game: game.ts forgets its kept gameRunning answer before and after each.
const GAME_START_STOP =
  /^(android:(play|closeGame|configureControllers|saveVideo)|launchNetplayDolphin|configureDolphin)/;
function gameStateChanged(name: string) {
  if (GAME_START_STOP.test(name)) (globalThis as any).__androidGameStateChanged?.();
}

/** The app's whole answer ({ result, payloadHash }) to an endpoint, or its error. */
function appCall(name: string, payload: unknown): Promise<any> {
  gameStateChanged(name);
  const callId = nextCallId++;
  return new Promise<any>((resolve, reject) => {
    const deadline = callDeadline(name);
    const timer =
      deadline === null
        ? undefined
        : setTimeout(() => {
            if (!pending.delete(callId)) return;
            timedOut.set(callId, name);
            console.warn(`[android] ${name}: no answer from the app in ${deadline / 1000} s`);
            reject(new Error(`The app did not answer ${name} in ${deadline / 1000} s`));
          }, deadline);
    const desktop = desktopAnswers(name);
    pending.set(callId, {
      desktop,
      resolve: (v) => {
        clearTimeout(timer);
        gameStateChanged(name);
        resolve(v);
      },
      reject: (e) => {
        clearTimeout(timer);
        gameStateChanged(name);
        noteUnhandled(e.message);
        reject(e);
      },
    });
    try {
      native().invoke(callId, name, desktop ? toDesktop(payload) : encode(payload));
    } catch (err) {
      clearTimeout(timer);
      pending.delete(callId);
      reject(err);
    }
  });
}

/** A request to one of the app's own endpoints (LauncherBridge): its result. */
export function callApp(name: string, payload: unknown): Promise<any> {
  return appCall(name, payload).then((response) => response?.result);
}

// For the fs stand-in (modules/fs.ts copyFile, statfs), which can't import this file.
(globalThis as any).__androidCallApp = callApp;

export const ipcRenderer = {
  emitLocal(name: string, payload: unknown) {
    window.__androidBridge!.emit(name, encode(payload));
  },
  invoke(name: string, ...args: any[]): Promise<any> {
    const local = localHandlers.get(name);
    if (local) return local(null, args.length <= 1 ? args[0] : args);
    return appCall(name, args.length <= 1 ? args[0] : args);
  },
  send(name: string, ...args: any[]): void {
    const payload = args.length <= 1 ? args[0] : args;
    native().send(name, desktopAnswers(name) ? toDesktop(payload) : encode(payload));
  },
  sendSync(name: string, ...args: any[]): any {
    const json = native().sendSync(name, encode(args.length <= 1 ? args[0] : args));
    // (All of them, defaults too: the desktop's backend knows the phone's.)
    if (name === "getAppSettingsSync" && desktopBackendOn()) return fromDesktop(json);
    const answer = decode(json);
    if (name === "getAppSettingsSync") {
      // The app keeps the changed settings; the defaults are the desktop's, with the phone's folders.
      const paths = decode(native().sendSync("android:paths", "null")) || {};
      return mergeSettings(androidDefaultSettings({ replays: paths.replays || "", disc: paths.disc }), answer);
    }
    return answer;
  },
  on(name: string, listener: Listener) {
    if (!listeners.has(name)) listeners.set(name, new Set());
    listeners.get(name)!.add(listener);
    return ipcRenderer;
  },
  once(name: string, listener: Listener) {
    const wrapped: Listener = (event, ...args) => {
      ipcRenderer.removeListener(name, wrapped);
      listener(event, ...args);
    };
    return ipcRenderer.on(name, wrapped);
  },
  removeListener(name: string, listener: Listener) {
    listeners.get(name)?.delete(listener);
    return ipcRenderer;
  },
  removeAllListeners(name?: string) {
    if (name) listeners.delete(name);
    else listeners.clear();
    return ipcRenderer;
  },
};

export const contextBridge = {
  exposeInMainWorld(key: string, api: unknown) {
    (window as any)[key] = api;
  },
};

export const shell = {
  async openExternal(url: string) {
    native().shell("openExternal", url);
  },
  async openPath(path: string) {
    native().shell("openPath", path);
    return "";
  },
  showItemInFolder(path: string) {
    native().shell("showItemInFolder", path);
  },
};

export const webUtils = {
  // A File from a picker or a drop has no path in a WebView. One of the app's own picker (phone/skins_parts.tsx) names it.
  getPathForFile(file: File & { androidPath?: string }): string {
    return file.androidPath ?? "";
  },
};

// Main-process names the shared modules import (src/utils/ipc.ts); never used in the renderer.
export const ipcMain = {
  handle(name: string, handler: (event: unknown, payload: any) => Promise<any>) {
    localHandlers.set(name, handler);
  },
  removeHandler(name: string) {
    localHandlers.delete(name);
  },
  on() {},
};

// --- electron.app / safeStorage for main-process modules in the page ------------------------------------------------
let appPaths: Record<string, string> | null = null;
function paths(): Record<string, string> {
  if (!appPaths) appPaths = decode(native().sendSync("android:paths", "null")) || {};
  return appPaths!;
}
export const app = {
  isPackaged: true,
  getPath(name: string): string {
    const p = paths();
    // userData: the launcher's own files (sessions.json, ...); the rest under the app's data folder.
    return name === "userData" ? p.launcher : name === "temp" ? p.cache : p.data;
  },
  getVersion: () => (window as any).electron?.bootstrap?.appVersion ?? "android",
  getName: () => "Brawl Online",
  getLocale: () => navigator.language,
  getAppPath: () => "/",
  on() {},
  whenReady: () => Promise.resolve(),
};
export const safeStorage = {
  isEncryptionAvailable: () => false,
  encryptString: (s: string) => s,
  decryptString: (s: string) => s,
};

// --- fetch: the accounts server has no CORS headers, so its requests go through the app ------------------------------
// The app answers the status and headers, then sends the body as `__androidStream` events as it reads it (the social
// and spectate streams are long-lived answers read as they come); events for an answer not yet here wait for it.
type StreamEvent = { id: number; chunk?: string; end?: boolean; error?: string };
const streamSinks = new Map<number, (e: StreamEvent) => void>();
const streamEarly = new Map<number, StreamEvent[]>();
// Answers that are over (ended, failed, aborted, or never handed to the page): the app can still send a chunk or two
// for one after an abort, which would otherwise wait in streamEarly for good. The newest 256 are kept.
const streamsDone = new Set<number>();
function streamDone(id: number) {
  streamEarly.delete(id);
  streamsDone.add(id);
  if (streamsDone.size > 256) streamsDone.delete(streamsDone.values().next().value as number);
}
function onStreamEvent(e: StreamEvent) {
  const sink = streamSinks.get(e.id);
  if (sink) sink(e);
  else if (!streamsDone.has(e.id)) streamEarly.set(e.id, [...(streamEarly.get(e.id) || []), e]);
}
// The app sends the pieces through window.__androidBridge.streams (LauncherBridge.streamChunk); an `__androidStream`
// event is the same thing one at a time.
ipcRenderer.on("__androidStream", (_event: unknown, e: StreamEvent) => onStreamEvent(e));

/** How many answers have stream events waiting for the page (electron_shim.test.ts). */
export function streamBacklog(): number {
  return streamEarly.size;
}

/** The app's answer to a call that already ran out of time: an HTTP answer's stream is closed and forgotten. */
function lateAnswer(callId: number, resultJson: string) {
  const name = timedOut.get(callId);
  timedOut.delete(callId);
  if (name !== "android:httpStream") return;
  const id = decode(resultJson)?.result?.id;
  if (typeof id !== "number") return;
  streamDone(id);
  void callApp("android:httpAbort", { id }).catch(() => undefined);
}

const pageFetch = window.fetch.bind(window);
// Brawl Online's servers, and GitHub's (Project Punch's release: its downloads send no CORS headers).
const APP_HOSTS = /^https:\/\/(([a-z0-9-]+\.)*brawlonline\.net|github\.com|api\.github\.com)(\/|$)/i;
function bytesToBase64(bytes: Uint8Array): string {
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}
function base64ToBytes(b64: string): Uint8Array {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}
function abortError(signal?: AbortSignal | null): unknown {
  return signal?.reason ?? new DOMException("The operation was aborted.", "AbortError");
}

window.fetch = async (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
  const url = typeof input === "string" ? input : input instanceof URL ? input.toString() : input.url;
  if (!APP_HOSTS.test(url)) return pageFetch(input, init);
  const signal = init?.signal ?? (input instanceof Request ? input.signal : undefined);
  if (signal?.aborted) throw abortError(signal);
  const headers: Record<string, string> = {};
  new Headers(init?.headers || (input instanceof Request ? input.headers : undefined)).forEach((v, k) => {
    headers[k] = v;
  });
  // A Request's own method and body when init doesn't give them.
  const method = String(init?.method || (input instanceof Request ? input.method : "") || "GET").toUpperCase();
  const request: Record<string, unknown> = { url, method, headers };
  const b =
    init?.body !== undefined && init?.body !== null
      ? init.body
      : input instanceof Request && input.body !== null
        ? new Uint8Array(await input.clone().arrayBuffer())
        : undefined;
  if (typeof b === "string") request.body = b;
  else if (b instanceof URLSearchParams) request.body = b.toString();
  else if (b instanceof Uint8Array) request.bodyBase64 = bytesToBase64(b);
  else if (b instanceof ArrayBuffer) request.bodyBase64 = bytesToBase64(new Uint8Array(b));
  else if (b instanceof Blob) request.bodyBase64 = bytesToBase64(new Uint8Array(await b.arrayBuffer()));

  // A request the app couldn't send or got no answer to (a phone's Remove friend said "Can't reach
  // the server" while the rest worked; cause not found): the reason in the log, and one more try for a request that
  // can be sent twice (GET, PUT, DELETE).
  const pending = callApp("android:httpStream", request).catch(async (err: unknown) => {
    console.warn(`[http] ${method} ${url.replace(/\?.*$/, "")}: ${err instanceof Error ? err.message : String(err)}`);
    if (!["GET", "HEAD", "PUT", "DELETE"].includes(method) || signal?.aborted) throw err;
    await new Promise((resolve) => setTimeout(resolve, 500));
    return callApp("android:httpStream", request);
  });
  const res: { id: number; status: number; headers: Record<string, string> } = await (signal
    ? Promise.race([
        pending,
        new Promise<never>((_, reject) => signal.addEventListener("abort", () => reject(abortError(signal)), { once: true })),
      ]).catch((err) => {
        // Aborted while waiting: the answer, when it comes, is closed.
        pending
          .then((r) => {
            if (!r) return undefined;
            streamDone(r.id);
            return callApp("android:httpAbort", { id: r.id });
          })
          .catch(() => undefined);
        throw err;
      })
    : pending);

  const id = res.id;
  let controller!: ReadableStreamDefaultController<Uint8Array>;
  let done = false;
  const finish = () => {
    done = true;
    streamSinks.delete(id);
    streamDone(id);
  };
  const body = new ReadableStream<Uint8Array>({
    start(c) {
      controller = c;
    },
    cancel() {
      if (!done) {
        finish();
        void callApp("android:httpAbort", { id }).catch(() => undefined);
      }
    },
  });
  const sink = (e: StreamEvent) => {
    if (done) return;
    if (e.chunk) controller.enqueue(base64ToBytes(e.chunk));
    if (e.error !== undefined) {
      finish();
      controller.error(new TypeError(`network error: ${e.error}`));
    } else if (e.end) {
      finish();
      controller.close();
    }
  };
  streamSinks.set(id, sink);
  for (const e of streamEarly.get(id) || []) sink(e);
  streamEarly.delete(id);
  signal?.addEventListener(
    "abort",
    () => {
      if (done) return;
      finish();
      controller.error(abortError(signal));
      void callApp("android:httpAbort", { id }).catch(() => undefined);
    },
    { once: true },
  );
  const nullBody = res.status === 204 || res.status === 304 || method === "HEAD";
  if (nullBody) {
    // No body to hand over; the stream's end event still comes and clears the sink.
    return new Response(null, { status: res.status, headers: res.headers || {} });
  }
  return new Response(body, { status: res.status, headers: res.headers || {} });
};
export const BrowserWindow = {
  getAllWindows: () => [] as any[],
};

export default { ipcRenderer, contextBridge, shell, webUtils, ipcMain, BrowserWindow, app, safeStorage };

// For tests (EmissaryRecomp's tools/android/launcher_eval.mjs): the page's requests to the app and its IPC.
(window as any).__androidLauncher = { callApp, ipcRenderer, unhandled: unhandledEndpoints };
