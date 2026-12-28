/** Whole megabytes, at least one. */
const megabytes = (bytes: number) => Math.max(1, Math.round(bytes / 1e6));

/** The words of Settings > Game client (game_client_view.tsx), in the Tauri mobile apps. */
export const GameClientMessages = {
  label: () => "Game client",
  description: () => "The program that plays the game on this device.",
  clientsLabel: () => "Game client",
  notInstalled: () => "Not installed",
  cantChange: () => "Close the game to change this.",
  starting: () => "The game client is starting. Try again in a moment.",
  versionsLabel: (name: string) => `${name} versions`,
  version: (name: string, version: string) => `${name} ${version}`,
  inUse: () => "In use",
  newest: () => "Newest",
  preview: () => "Preview",
  offlineOnly: () => "Offline only",
  offlineOnlyHint: () =>
    "Online matches need the newest version. This one plays offline and against players on the same version.",
  pinned: () => "Kept: updates are offered, not installed",
  notDownloaded: () => "Not downloaded",
  unusable: (reason: string) => reason,
  use: () => "Use",
  goBack: () => "Go back to this",
  tryPreview: () => "Try preview",
  leavePreview: () => "Leave preview",
  pin: () => "Keep",
  unpin: () => "Allow updates",
  oneVersion: (name: string) =>
    `This app has one version of ${name}. To go back to an earlier one, install an earlier version of the app.`,
  install: () => "Install",
  update: () => "Update",
  takeReleased: () => "Use the released one",
  addedByYou: () => "Added by you",
  newerBuild: () => "A newer build is available",
  nothingToInstall: (name: string) => `${name}: there is nothing to download yet. You can add it from a file.`,
  showOlder: (count: number) => `Show ${count} older ${count === 1 ? "version" : "versions"}`,
  downloadTitle: (name: string, version: string) => `Download ${name} ${version}?`,
  downloadBody: (bytes: number) =>
    `The download is ${megabytes(bytes)} MB and comes from GitHub. Installed, it takes about three times that.`,
  replaceBody: () => "It replaces the one you added yourself.",
  download: () => "Download",
  downloading: (name: string, version: string, done: number, total: number) =>
    `Downloading ${name} ${version}: ${Math.floor(done / 1e6)} of ${megabytes(total)} MB. Keep the app open.`,
  installing: (name: string, version: string) => `Installing ${name} ${version}`,
  cancel: () => "Cancel",
  addLabel: () => "Add a client",
  addDescription: () => "From a file or folder on this device, such as a test version.",
  fromFile: () => "From a file",
  fromFolder: () => "From a folder",
  addTitle: () => "Add a game client?",
  addBody: () => "A game client is a program. Only add one from somebody you trust.",
  addFileBody: () => "Choose the client's zip.",
  addFolderBody: () =>
    "Choose the client's own folder, the one with ppo-engine.json. All of the folder you choose is copied first.",
  choose: () => "Choose",
  lookupFailed: (why: string) => `The versions to download could not be looked up: ${why}`,
  failed: (why: string) => `The game client could not be changed: ${why}`,
};
