// desktop_backend.ts - the page's side of the desktop's own backend in the app (docs/design/android-backend.md): on, the
// app answers the page's calls with it, and the old copies of the desktop's modules in the page (main.ts) stay out.
//
// Its values travel as the desktop's do (tauri/codec.ts); the app's own calls keep the plain JSON of electron_shim.ts.
import { decode, encode, wellFormed } from "../tauri/codec";

/** Which calls the app answers itself with it on (DesktopBackend.java appsOwn): names, and beginnings of names. */
export type AppsOwn = { names: string[]; beginnings: string[] };

let own: AppsOwn | null = null;

/** What `android:paths` says at the page's start; nothing: the old backend. */
export function setDesktopBackend(from: AppsOwn | null | undefined): void {
  own = from ?? null;
}

export function desktopBackendOn(): boolean {
  return own !== null;
}

/** The desktop's backend answers the call `name`. */
export function desktopAnswers(name: string): boolean {
  return own !== null && !own.names.includes(name) && !own.beginnings.some((b) => name.startsWith(b));
}

export function toDesktop(value: unknown): string {
  return JSON.stringify(wellFormed(encode(value)));
}

export function fromDesktop(json: string): any {
  return decode(JSON.parse(json));
}

/** The switch in Settings > Game, asked of the app. */
export type BackendSwitch = {
  available: boolean;
  on: boolean;
  problem: string | null;
};
