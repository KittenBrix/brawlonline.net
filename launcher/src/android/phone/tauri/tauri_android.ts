/** The Tauri Android app: iOS has this bundle too, and keeps upstream's pages. */
export const TAURI_ANDROID =
  window.launcher?.bootstrap?.isTauriMobile === true && window.launcher.bootstrap.isIos !== true;
