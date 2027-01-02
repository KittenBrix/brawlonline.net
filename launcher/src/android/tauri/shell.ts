// tauri/shell.ts - the desktop's src/tauri/bridge/shell.ts on Android: the app opens links and folders.
import { shell as appShell } from "../electron_shim";

export const shell = {
  openPath: (path: string): Promise<string> => appShell.openPath(path),
  openExternal: (url: string): Promise<void> => appShell.openExternal(url),
  showItemInFolder: (path: string): void => appShell.showItemInFolder(path),
  /** (Android lets no app bring itself to the front.) */
  showLauncher: (): void => {},
};
