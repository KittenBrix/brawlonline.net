// fs.ts - the `fs` / `fs/promises` calls the main-process modules run in the page make (ANDROID.md: accounts'
// sessions, social's chat history and shared files, spectate's live game file), as synchronous requests to the app
// (LauncherBridge's android:fs, LauncherFiles.java), inside the app's own folders. Binary data travels as base64.
import { Buffer } from "buffer";

type FsAnswer = { ok: boolean; data?: any; error?: string; code?: string };

function fsCall(op: string, args: Record<string, unknown>): FsAnswer {
  const bridge = window.AndroidLauncherBridge;
  if (!bridge) throw new Error("AndroidLauncherBridge is missing");
  const answer: FsAnswer = JSON.parse(bridge.sendSync("android:fs", JSON.stringify({ op, ...args })) || "null") || {
    ok: false,
    error: "no answer",
  };
  if (!answer.ok) {
    const err: any = new Error(`${answer.code || "EIO"}: ${answer.error || `${op} failed`}`);
    err.code = answer.code;
    throw err;
  }
  return answer;
}

function encodingOf(options: unknown): string | undefined {
  if (typeof options === "string") return options;
  if (options && typeof options === "object" && "encoding" in options) return (options as any).encoding ?? undefined;
  return undefined;
}

function payload(data: unknown): { data?: string; dataBase64?: string } {
  if (typeof data === "string") return { data };
  if (data instanceof Uint8Array) return { dataBase64: Buffer.from(data.buffer, data.byteOffset, data.byteLength).toString("base64") };
  if (data instanceof ArrayBuffer) return { dataBase64: Buffer.from(data).toString("base64") };
  return { data: String(data) };
}

export function readFileSync(path: string, options?: unknown): any {
  const enc = encodingOf(options);
  const answer = fsCall("read", { path, binary: !enc });
  return enc ? (answer.data ?? "") : Buffer.from(answer.data ?? "", "base64");
}
export function writeFileSync(path: string, data: unknown, _options?: unknown): void {
  fsCall("write", { path, ...payload(data) });
}
export function appendFileSync(path: string, data: unknown, _options?: unknown): void {
  fsCall("append", { path, ...payload(data) });
}
export function existsSync(path: string): boolean {
  try {
    return fsCall("exists", { path }).data === "true";
  } catch {
    return false;
  }
}
export function mkdirSync(path: string, _options?: unknown): void {
  fsCall("mkdir", { path });
}
export function renameSync(from: string, to: string): void {
  fsCall("rename", { path: from, to });
}
export function unlinkSync(path: string): void {
  fsCall("delete", { path });
}
export function rmSync(path: string, options?: { recursive?: boolean; force?: boolean }): void {
  try {
    fsCall("rm", { path, recursive: !!options?.recursive });
  } catch (err: any) {
    if (!(options?.force && err?.code === "ENOENT")) throw err;
  }
}
export function rmdirSync(path: string): void {
  fsCall("rmdir", { path });
}
/** A folder's names, or with `withFileTypes` Node's Dirents (the games store lists its games' folders so). */
export function readdirSync(path: string, options?: { withFileTypes?: boolean } | string): any[] {
  const names = fsCall("readdir", { path }).data as string[];
  if (typeof options !== "object" || !options?.withFileTypes) return names;
  return names.map((name) => {
    let file = false;
    let dir = false;
    try {
      const s = statSync(`${path.replace(/\/+$/, "")}/${name}`);
      file = s.isFile();
      dir = s.isDirectory();
    } catch {
      // gone since the listing: neither
    }
    return {
      name,
      parentPath: path,
      path,
      isFile: () => file,
      isDirectory: () => dir,
      isSymbolicLink: () => false,
      isFIFO: () => false,
      isSocket: () => false,
      isBlockDevice: () => false,
      isCharacterDevice: () => false,
    };
  });
}
export function linkSync(from: string, to: string): void {
  fsCall("link", { path: from, to });
}
export function statSync(path: string) {
  const s = fsCall("stat", { path }).data as { size: number; mtimeMs: number; file: boolean; dir: boolean };
  return {
    size: s.size,
    mtimeMs: s.mtimeMs,
    mtime: new Date(s.mtimeMs),
    birthtime: new Date(s.mtimeMs),
    birthtimeMs: s.mtimeMs,
    isFile: () => s.file,
    isDirectory: () => s.dir,
  };
}
export function mkdtempSync(prefix: string): string {
  return fsCall("mkdtemp", { path: prefix }).data as string;
}

/** fs/promises' FileHandle, for files written in order (spectate's live game file, social's exclusive create). */
export class FileHandle {
  constructor(readonly fd: number) {}
  /**
   * Node's two forms: (buffer, offset, length, position) and (string, position). A position writes there (a file
   * opened r+, a+ or w+: the SD cards' FAT, brawl_assets/fat32_writer.ts); none, where the last write ended.
   */
  async write(data: unknown, offset?: number | null, length?: number, position?: number | null) {
    let bytes = data;
    let at = -1;
    if (data instanceof Uint8Array) {
      const from = typeof offset === "number" ? offset : 0;
      bytes = data.subarray(from, from + (typeof length === "number" ? length : data.byteLength - from));
      at = typeof position === "number" ? position : -1;
    } else if (typeof offset === "number") {
      at = offset;
    }
    fsCall("hwrite", { path: "", handle: this.fd, position: at, ...payload(bytes) });
    return { bytesWritten: typeof bytes === "string" ? bytes.length : (bytes as Uint8Array).byteLength, buffer: data };
  }
  async truncate(length = 0) {
    fsCall("htruncate", { path: "", handle: this.fd, length });
  }
  async writeFile(data: unknown) {
    await this.write(data);
  }
  /** Reads `length` bytes at `position` (or where the last read ended) into `buffer` at `offset`. */
  async read(buffer: Uint8Array, offset = 0, length = buffer.byteLength - offset, position: number | null = null) {
    const data = Buffer.from(
      fsCall("hread", { path: "", handle: this.fd, length, position: position ?? -1 }).data as string,
      "base64",
    );
    buffer.set(data, offset);
    return { bytesRead: data.byteLength, buffer };
  }
  async stat() {
    const s = fsCall("hstat", { path: "", handle: this.fd }).data as { size: number; mtimeMs: number };
    return { size: s.size, mtimeMs: s.mtimeMs, mtime: new Date(s.mtimeMs), birthtime: new Date(s.mtimeMs), isFile: () => true, isDirectory: () => false };
  }
  async sync() {
    fsCall("hsync", { path: "", handle: this.fd });
  }
  async datasync() {
    await this.sync();
  }
  async close() {
    fsCall("hclose", { path: "", handle: this.fd });
  }
}
export function openSync(path: string, flags = "r"): number {
  return fsCall("open", { path, flags }).data as number;
}

// fs.promises' reads of binary files and writes of large data go to the app asynchronously (android:fsAsync): the app
// reads or writes on its own thread, and the page goes on meanwhile, where android:fs (sendSync) holds up the page's
// thread for the whole file and its base64 (a 16 MB zip held it for seconds). Small writes and text reads stay
// synchronous (one call, no wait for an answer). The app runs these one at a time in order, and while any is under
// way the next ones queue behind it too, so the promise calls' reads and writes keep their order.
const ASYNC_FROM_BYTES = 64 * 1024;
let asyncUnderWay = 0;
function large(data: unknown): boolean {
  if (typeof data === "string") return data.length >= ASYNC_FROM_BYTES * 4;
  if (data instanceof Uint8Array || data instanceof ArrayBuffer) return data.byteLength >= ASYNC_FROM_BYTES;
  return false;
}
async function fsCallAsync(op: string, args: Record<string, unknown>): Promise<FsAnswer> {
  asyncUnderWay++;
  try {
    const answer: FsAnswer = (await appCall("android:fsAsync", { op, ...args })) || { ok: false, error: "no answer" };
    if (!answer.ok) {
      const err: any = new Error(`${answer.code || "EIO"}: ${answer.error || `${op} failed`}`);
      err.code = answer.code;
      throw err;
    }
    return answer;
  } finally {
    asyncUnderWay--;
  }
}
async function readFileAsync(path: string, options?: unknown): Promise<any> {
  const enc = encodingOf(options);
  if (enc && !asyncUnderWay) return readFileSync(path, options);
  const answer = await fsCallAsync("read", { path, binary: !enc });
  return enc ? (answer.data ?? "") : Buffer.from(answer.data ?? "", "base64");
}
async function writeAsync(op: "write" | "append", path: string, data: unknown): Promise<void> {
  if (!asyncUnderWay && !large(data)) {
    fsCall(op, { path, ...payload(data) });
    return;
  }
  await fsCallAsync(op, { path, ...payload(data) });
}

export const promises = {
  readFile: (path: string, options?: unknown) => readFileAsync(path, options),
  writeFile: (path: string, data: unknown, _options?: unknown) => writeAsync("write", path, data),
  appendFile: (path: string, data: unknown, _options?: unknown) => writeAsync("append", path, data),
  mkdir: async (path: string, options?: unknown) => mkdirSync(path, options),
  rename: async (from: string, to: string) => renameSync(from, to),
  unlink: async (path: string) => unlinkSync(path),
  rm: async (path: string, options?: { recursive?: boolean; force?: boolean }) => rmSync(path, options),
  rmdir: async (path: string) => rmdirSync(path),
  readdir: async (path: string, options?: { withFileTypes?: boolean } | string) => readdirSync(path, options),
  link: async (from: string, to: string) => linkSync(from, to),
  stat: async (path: string) => statSync(path),
  lstat: async (path: string) => statSync(path),
  chmod: async (_path: string, _mode: number) => undefined,
  mkdtemp: async (prefix: string) => mkdtempSync(prefix),
  access: async (path: string) => {
    if (!existsSync(path)) {
      const err: any = new Error(`ENOENT: ${path}`);
      err.code = "ENOENT";
      throw err;
    }
  },
  open: async (path: string, flags = "r", _mode?: number) => new FileHandle(openSync(path, flags)),
  // A copy by the app (an SD card is GBs: never through the page), and the free space where a file goes.
  copyFile: async (from: string, to: string, _mode?: number) => {
    await appCall("android:copyFile", { from, to, job: `copy-${Date.now()}` });
  },
  statfs: async (path: string) => {
    const free = await appCall("android:freeBytes", { path });
    if (typeof free !== "number") {
      const err: any = new Error(`ENOENT: ${path}`);
      err.code = "ENOENT";
      throw err;
    }
    return { bavail: free, bsize: 1, blocks: 0, bfree: free, type: 0, files: 0, ffree: 0 };
  },
};

/** An app endpoint (electron_shim's callApp, reached without importing it: it imports this file's users). */
function appCall(name: string, payload: unknown): Promise<any> {
  return (globalThis as any).__androidCallApp(name, payload);
}

export const constants = { F_OK: 0, R_OK: 4, W_OK: 2, X_OK: 1, COPYFILE_EXCL: 1, COPYFILE_FICLONE: 2, COPYFILE_FICLONE_FORCE: 4 };

export const {
  readFile,
  writeFile,
  appendFile,
  mkdir,
  rename,
  unlink,
  rm,
  rmdir,
  readdir,
  link,
  stat,
  lstat,
  chmod,
  mkdtemp,
  access,
  open,
  copyFile,
  statfs,
} = promises;

export default {
  readFileSync,
  writeFileSync,
  appendFileSync,
  existsSync,
  mkdirSync,
  renameSync,
  unlinkSync,
  rmSync,
  rmdirSync,
  readdirSync,
  linkSync,
  statSync,
  mkdtempSync,
  openSync,
  promises,
  constants,
};
