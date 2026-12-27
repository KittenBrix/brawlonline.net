// support_box_messages.ts - what the Help page says after "Download logs", in the Tauri apps. Upstream's text names the
// path the save dialog answered: on Android that is a file of the app's cache, gone once it is copied into the
// document the player chose, and on iOS it is inside the app's Documents. The phone bundles use this module wherever
// the app imports support_box.messages (README.md beside this folder); this file's own import of it is upstream's.
import { SupportBoxMessages as UpstreamSupportBoxMessages } from "../../../renderer/pages/settings/help_page/support_box/support_box.messages";

/** The file's name in a path of either separator. */
export const fileNameOf = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

const bootstrap = () => (typeof window === "undefined" ? undefined : window.launcher?.bootstrap);

const own = {
  logsSaved: (zipPath: string) =>
    bootstrap()?.isIos === true
      ? `Saved your logs as ${fileNameOf(zipPath)}. Find it in the Files app, under this app's folder.`
      : `Saved your logs as ${fileNameOf(zipPath)}.`,
};

export const SupportBoxMessages = {
  ...UpstreamSupportBoxMessages,
  // Only the Tauri apps: upstream's own words anywhere else.
  get logsSaved() {
    return bootstrap()?.isTauriMobile === true ? own.logsSaved : UpstreamSupportBoxMessages.logsSaved;
  },
};
