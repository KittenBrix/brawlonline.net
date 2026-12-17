// tauri/files.ts - the desktop's src/tauri/bridge/files.ts on Android: the page's path helpers (aliased in
// webpack.config.android.ts).
import { pathExists as exists } from "fs-extra";
import nodePath from "path";
import { isSubdirectory as sub } from "utils/is_subdirectory";

import { webUtils } from "../electron_shim";

export const path = nodePath;

export function pathExists(target: string): Promise<boolean> {
  return exists(target);
}

export function isSubdirectory(parent: string, dir: string): boolean {
  return sub(parent, dir);
}

/** A File from a picker or a drop has no path in a WebView (games are added with the app's picker). */
export function getPathForFile(file: File): string {
  return webUtils.getPathForFile(file);
}
