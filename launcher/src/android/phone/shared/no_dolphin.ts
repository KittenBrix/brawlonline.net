/** The Tauri apps without a Dolphin: iOS, and Android's unless one was built in (bootstrap.hasDolphin). */
export const NO_DOLPHIN =
  window.launcher?.bootstrap?.isTauriMobile === true && window.launcher.bootstrap.hasDolphin !== true;
