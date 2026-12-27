// entry.ts - the Android WebView bundle's first module (ANDROID.md): the desktop preload, run in the page itself,
// puts `window.electron` in place (its `electron` import is src/android/electron_shim.ts), the main-process modules
// that run in the page register their handlers (main.ts), then the renderer starts.
import "./process_polyfill";
import "../main/preload";

import { desktopBackendOn } from "./desktop_backend";
import { ipcRenderer } from "./electron_shim";
import { setupViewport } from "./viewport";

// One backend at a time: the desktop's own in the app, or its old copy here, whose modules start with their import.
if (desktopBackendOn()) {
  require("./desktop_backend_main");
} else {
  require("./main");
}

setupViewport(ipcRenderer.sendSync("getAppSettingsSync")?.settings?.interfaceZoom);

// The pages' Android-only styles (renderer/styles/styles.scss: the app held sideways).
document.documentElement.dataset.android = "";
