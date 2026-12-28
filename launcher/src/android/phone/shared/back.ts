// back.ts - the phone's Back (Android's Back button or swipe), decided by what the page shows, not by the web view's
// history: the router mixes push and replace (Settings opens by replacing the page it covers and closes by pushing
// it), so the history is not the screens' order. MainActivity.kt asks `window.__ppoBack()`; false means the page is
// at its front menu with nothing open, and the app goes to the home screen. In the phone bundles' entries
// (.erb/configs/phone_layout.ts); nothing of upstream's changes.
//
// In order: the top-most open window (a dialog, menu or popover: closed as Escape closes it); Settings (back to the
// page it was opened over); a page's own deeper address (one level up); another page (the front menu, Play).

/** The front menu: the default page of the main shell (renderer/app/create.tsx). */
export const FRONT_MENU = "/main/play";

/** Where Back goes from this address, or null when it is the front menu (or an address that isn't known). */
export function backTarget(path: string, lastMain: string = FRONT_MENU): string | null {
  const clean = path.replace(/\/+$/, "");
  if (clean === "/settings" || clean.startsWith("/settings/")) {
    return lastMain;
  }
  const parts = clean.split("/").filter(Boolean);
  if (parts[0] !== "main" || parts.length < 2) {
    // The first-run page, or the root address: the front menu.
    return clean === FRONT_MENU ? null : parts[0] === "landing" ? null : FRONT_MENU;
  }
  if (parts.length > 2) {
    return `/${parts.slice(0, -1).join("/")}`;
  }
  return clean === FRONT_MENU ? null : FRONT_MENU;
}

/** The top-most open modal (MUI dialogs, menus and popovers are Modals), if any. */
export function topModal(doc: Document): HTMLElement | null {
  const open = Array.from(doc.querySelectorAll<HTMLElement>(".MuiModal-root")).filter(
    (modal) => modal.getAttribute("aria-hidden") !== "true" && !modal.classList.contains("MuiModal-hidden"),
  );
  return open.at(-1) ?? null;
}

const pathOf = () => window.location.hash.replace(/^#/, "").split("?")[0] || "/";

let lastMain = FRONT_MENU;

function remember() {
  const path = pathOf();
  if (!path.startsWith("/settings") && path.startsWith("/main")) {
    lastMain = path;
  }
}

/** true: the page took the Back. */
export function handleBack(): boolean {
  const modal = topModal(document);
  if (modal) {
    modal.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", code: "Escape", keyCode: 27, bubbles: true }));
    return true;
  }
  const target = backTarget(pathOf(), lastMain);
  if (target === null) {
    return false;
  }
  // Replaces the entry: the history is not what Back follows.
  window.location.replace(`#${target}`);
  return true;
}

if (typeof window !== "undefined") {
  remember();
  window.addEventListener("hashchange", remember);
  window.addEventListener("popstate", remember);
  (window as unknown as { __ppoBack: () => boolean }).__ppoBack = handleBack;
}
