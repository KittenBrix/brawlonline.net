// tauri/host.ts - the desktop's src/tauri/bridge/host.ts on Android (ANDROID.md): the page's calls by channel
// name go to electron_shim.ts's ipcRenderer, which answers them from the backend modules in the page (main.ts) or
// asks the app (LauncherBridge.java). Aliased in webpack.config.android.ts.
import { ipcRenderer } from "../electron_shim";

export type ChannelListener = (...args: unknown[]) => void;

export type BridgeStart = {
  platform: string;
  cwd: string;
  driveCwds: Record<string, string>;
  syncUrl: string;
  invokeKey: string;
};

export const start: BridgeStart = { platform: "linux", cwd: "/", driveCwds: {}, syncUrl: "", invokeKey: "" };

/** No WebView2 line here: a File's path is never asked for this way. */
export function sendWithObjects(_channel: string, _args: unknown[], _objects: unknown[]): boolean {
  return false;
}

/** As the desktop: an endpoint's answer comes back as `{ result }`. */
export async function invoke(channel: string, payload?: unknown): Promise<unknown> {
  return ipcRenderer.invoke(channel, payload);
}

/** A call the desktop's Rust app answers itself ("ppo:..."); here the shim's handlers, the answer bare. */
export async function hostCall<T>(name: string, payload: unknown = {}): Promise<T> {
  const answer = (await ipcRenderer.invoke(name, payload)) as { result?: T } | T;
  return (answer && typeof answer === "object" && "result" in (answer as object) ? (answer as any).result : answer) as T;
}

export function send(channel: string, ...args: unknown[]): void {
  ipcRenderer.send(channel, ...args);
}

export function sendSync(channel: string, ...args: unknown[]): unknown {
  return ipcRenderer.sendSync(channel, ...args);
}

const wrapped = new Map<ChannelListener, (event: unknown, ...args: unknown[]) => void>();

/** The desktop's listeners get the payload alone; the shim's, an event first. */
export function on(channel: string, listener: ChannelListener): void {
  const w = wrapped.get(listener) ?? ((_event: unknown, ...args: unknown[]) => listener(...args));
  wrapped.set(listener, w);
  ipcRenderer.on(channel, w as any);
}

export function off(channel: string, listener: ChannelListener): void {
  const w = wrapped.get(listener);
  if (w) ipcRenderer.removeListener(channel, w as any);
}
