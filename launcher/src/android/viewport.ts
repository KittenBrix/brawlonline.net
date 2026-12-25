// viewport.ts - the page's size on a phone (ANDROID.md). The desktop window opens at 1280x750 and its UI is laid
// out for that; a phone's WebView is about 800x360 CSS pixels at its own scale. The viewport is set so the page is
// 720 CSS pixels tall (the phone's width for its aspect, about 1560 on a 19.5:9 screen), and Settings > Appearance's
// Interface zoom scales it as the desktop's zoom factor does. Held upright (the launcher turns with the phone), the
// page is the desktop window's narrowest (main/interface_zoom.ts MIN_WINDOW, 980) at 100 % and narrower as the zoom
// grows (490 at 200 %): the sidebar folds itself below 760 (app/shell/sidebar.tsx), as the players rail does below
// 1150, and Settings' menu narrows. A two-finger pinch changes Interface zoom too (setupPinchZoom).
import { INTERFACE_ZOOM_LEVELS } from "@common/interface_zoom";

import { ipcRenderer } from "./electron_shim";

const BASE_HEIGHT = 720;
const PORTRAIT_WIDTH = 980;
/** Held sideways the page is no narrower than a 19.5:9 phone's at 200 %: a 16:9 screen's would be 640, which
    usePhoneLayout and the sidebar take for a phone held upright. */
const LANDSCAPE_MIN = 780;
let zoom = 100;

function apply() {
  const w = Math.max(window.screen.width, window.screen.height);
  const h = Math.min(window.screen.width, window.screen.height);
  const portrait = window.innerHeight > window.innerWidth;
  const cssHeight = (BASE_HEIGHT * 100) / zoom;
  const width = Math.round(portrait ? (PORTRAIT_WIDTH * 100) / zoom : Math.max((cssHeight * w) / h, LANDSCAPE_MIN));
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

const PINCH_START = 0.2;

/** How many of the screen's px one CSS px of the page is (the viewport changes it; the screen does not). */
function cssToScreen(): number {
  const portrait = window.innerHeight > window.innerWidth;
  const sw = window.screen.width;
  const sh = window.screen.height;
  const screenWidth = portrait ? Math.min(sw, sh) : Math.max(sw, sh);
  return screenWidth / Math.max(window.innerWidth, 1);
}

/** The distance between the first two touches in the screen's px, which a change of the viewport does not change. */
function pinchDistance(touches: TouchList): number {
  const dx = touches[0].clientX - touches[1].clientX;
  const dy = touches[0].clientY - touches[1].clientY;
  return Math.hypot(dx, dy) * cssToScreen();
}

/** The point between the first two touches, in CSS px. */
function midpoint(touches: TouchList): { x: number; y: number } {
  return { x: (touches[0].clientX + touches[1].clientX) / 2, y: (touches[0].clientY + touches[1].clientY) / 2 };
}

/**
 * Two fingers spread or pinched make the page bigger or smaller: the zoom moves through Interface zoom's levels as the
 * fingers move (the page is laid out again at each level, not every frame), and the level reached when a finger is
 * lifted is kept in the setting, as Settings > Appearance's slider keeps it.
 */
function setupPinchZoom() {
  // A pinch starts changing the zoom only once the fingers' spread has changed by PINCH_START (a fifth) more than
  // they moved together; until then the two fingers scroll the page as usual, so a two-finger scroll of a list
  // doesn't zoom it.
  let pinch: { distance: number; zoom: number; mid: { x: number; y: number }; active: boolean } | null = null;
  document.addEventListener(
    "touchstart",
    (e) => {
      if (e.touches.length === 2) {
        const distance = pinchDistance(e.touches);
        pinch = distance > 0 ? { distance, zoom, mid: midpoint(e.touches), active: false } : null;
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
      const ratio = pinchDistance(e.touches) / pinch.distance;
      if (!pinch.active) {
        const mid = midpoint(e.touches);
        const moved = Math.hypot(mid.x - pinch.mid.x, mid.y - pinch.mid.y) * cssToScreen();
        const spread = Math.abs(ratio - 1) * pinch.distance;
        if (Math.abs(ratio - 1) < PINCH_START || spread < moved) {
          return;
        }
        pinch.active = true;
      }
      e.preventDefault();
      const level = nearestLevel(pinch.zoom * ratio);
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
      void window.launcher.settings.updateSettings([{ key: "interfaceZoom", value: zoom }]);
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
