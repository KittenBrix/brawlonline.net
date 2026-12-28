// pick_for_input.ts - a page's file input in the Tauri Android app: the web view gives a picked file no path, so the app's
// own file dialog is asked instead (app/src/mobile/android/open_dialog.rs copies what is picked and answers the paths).
import log from "electron-log";

/** The input's `accept` as the dialog's endings. */
const endings = (accept: string) =>
  accept
    .split(",")
    .map((one) => one.trim())
    .filter((one) => one.startsWith("."))
    .map((one) => one.slice(1));

/** What the app's dialog gave, as the files of an input: tauri/bridge/files.ts reads each one's path. */
async function pick(input: HTMLInputElement): Promise<File[]> {
  const extensions = endings(input.accept);
  const { canceled, filePaths } = await window.launcher.common.showOpenDialog({
    properties: input.multiple ? ["openFile", "multiSelections"] : ["openFile"],
    ...(extensions.length > 0 && { filters: [{ name: "", extensions }] }),
  });
  return canceled
    ? []
    : filePaths.map((path) =>
        Object.assign(new File([], path.slice(path.lastIndexOf("/") + 1)), { androidPath: path }),
      );
}

/** For a click listener on the document, while a page with such inputs is there. */
export function pickForInput(event: MouseEvent) {
  const input = event.target;
  if (!(input instanceof HTMLInputElement) || input.type !== "file") {
    return;
  }
  event.preventDefault();
  void pick(input)
    .then((files) => {
      if (files.length > 0) {
        Object.defineProperty(input, "files", { value: files, configurable: true });
        input.dispatchEvent(new Event("change", { bubbles: true }));
      }
    })
    .catch((e) => log.warn("The files could not be picked", e));
}
