// viewport.ts - the page's size on a phone (ANDROID.md). The desktop window opens at 1280x750 and its UI is laid
// out for that; a phone's WebView is about 800x360 CSS pixels at its own scale. The viewport is set so the page is
// 720 CSS pixels tall (the phone's width for its aspect, about 1560 on a 19.5:9 screen), and Settings > Appearance's
// Interface zoom scales it as the desktop's zoom factor does. Held upright (the launcher turns with the phone), the
// page is the desktop window's narrowest (main/interface_zoom.ts MIN_WINDOW, 980) at 100 % or below; zoom above
// 100 % widens it but never narrows it past that: the sidebar folds itself below 760 (app/shell/sidebar.tsx), as
// the players rail does below 1150, and Settings' menu narrows. A two-finger pinch changes Interface zoom too
// (setupPinchZoom).
import { INTERFACE_ZOOM_LEVELS } from "@common/interface_zoom";

import { ipcRenderer } from "./electron_shim";

const BASE_HEIGHT = 720;
const PORTRAIT_WIDTH = 980;
let zoom = 100;

function apply() {
  const w = Math.max(window.screen.width, window.screen.height);
  const h = Math.min(window.screen.width, window.screen.height);
  const portrait = window.innerHeight > window.innerWidth;
  const cssHeight = (BASE_HEIGHT * 100) / zoom;
  // Upright, a zoom above 100 % cannot narrow the page below the desktop's smallest window.
  const width = Math.round(portrait ? Math.max(PORTRAIT_WIDTH, (PORTRAIT_WIDTH * 100) / zoom) : (cssHeight * w) / h);
  let meta = document.querySelector('meta[name="viewport"]') as HTMLMetaElement | null;
  if (!meta) {
    meta = document.createElement("meta");
    meta.name = "viewport";
    document.head.appendChild(meta);
  }
  meta.content = `width=${width}, user-scalable=no`;
}

/** The level nearest `value`, kept to the first and last levels. */
function nearestLevel(value: number): number {
  let nearest: number = INTERFACE_ZOOM_LEVELS[0];
  for (const level of INTERFACE_ZOOM_LEVELS) {
    if (Math.abs(level - value) < Math.abs(nearest - value)) {
      nearest = level;
    }
  }
  return nearest;
}

/** The distance between the first two touches in the screen's px, which a change of the viewport does not change. */
function pinchDistance(touches: TouchList): number {
  const portrait = window.innerHeight > window.innerWidth;
  const sw = window.screen.width;
  const sh = window.screen.height;
  const screenWidth = portrait ? Math.min(sw, sh) : Math.max(sw, sh);
  const cssToScreen = screenWidth / Math.max(window.innerWidth, 1);
  const dx = touches[0].clientX - touches[1].clientX;
  const dy = touches[0].clientY - touches[1].clientY;
  return Math.hypot(dx, dy) * cssToScreen;
}

/**
 * Two fingers spread or pinched make the page bigger or smaller: the zoom moves through Interface zoom's levels as the
 * fingers move (the page is laid out again at each level, not every frame), and the level reached when a finger is
 * lifted is kept in the setting, as Settings > Appearance's slider keeps it.
 */
function setupPinchZoom() {
  let pinch: { distance: number; zoom: number } | null = null;
  document.addEventListener(
    "touchstart",
    (e) => {
      if (e.touches.length === 2) {
        const distance = pinchDistance(e.touches);
        pinch = distance > 0 ? { distance, zoom } : null;
      }
    },
    { passive: true },
  );
  document.addEventListener(
    "touchmove",
    (e) => {
      if (!pinch || e.touches.length !== 2) {
        return;
      }
      e.preventDefault();
      const level = nearestLevel((pinch.zoom * pinchDistance(e.touches)) / pinch.distance);
      if (level !== zoom) {
        zoom = level;
        apply();
      }
    },
    { passive: false },
  );
  const end = (e: TouchEvent) => {
    if (!pinch || e.touches.length >= 2) {
      return;
    }
    const started = pinch.zoom;
    pinch = null;
    if (zoom !== started) {
      void window.electron.settings.updateSettings([{ key: "interfaceZoom", value: zoom }]);
    }
  };
  document.addEventListener("touchend", end, { passive: true });
  document.addEventListener("touchcancel", end, { passive: true });
}

export function setupViewport(initialZoom: number | undefined) {
  if (typeof initialZoom === "number" && initialZoom > 0) {
    zoom = initialZoom;
  }
  apply();
  setupPinchZoom();
  window.addEventListener("resize", apply);
  ipcRenderer.on("settings_settingChanged", (_e: unknown, payload: { updates?: { key: string; value: unknown }[] }) => {
    const update = payload?.updates?.find((u) => u.key === "interfaceZoom");
    if (update && typeof update.value === "number" && update.value > 0) {
      zoom = update.value;
      apply();
    }
  });
}
