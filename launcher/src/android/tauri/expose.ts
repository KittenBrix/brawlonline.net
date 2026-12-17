// tauri/expose.ts - the desktop's src/tauri/bridge/expose.ts on Android: the page's API on its window. The pages
// read `window.launcher`; the Android modules from before 0.2.50 read `window.electron`, the same object.
export function exposeOnWindow(key: string, api: unknown): void {
  (window as any)[key] = api;
  if (key === "launcher") (window as any).electron = api;
}
