import type { OldAppPart } from "engines/ipc";

const NAMES: Record<OldAppPart, string> = {
  replays: "Replays",
  textures: "Texture packs",
  settings: "Settings",
  signIn: "Sign-in",
  skins: "Skins",
  stages: "Stages",
  music: "Music",
  disc: "The extracted disc",
};

const size = (bytes: number) =>
  bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(bytes / 1e6))} MB`;
const files = (count: number) => `${count} ${count === 1 ? "file" : "files"}`;

/** The words of "Bring data from the old app" (old_app_import.tsx), in the Tauri Android app. */
export const OldAppMessages = {
  label: () => "Bring data from the old app",
  description: () => "Replays, texture packs and more from the BrawlOnline app you had before.",
  start: () => "Bring data",
  waiting: () => "Your sign-in is ready. Close the app from the recent apps and open it again.",
  title: () => "Bring data from the old app?",
  firstRun: () => "The old BrawlOnline app is on this phone. You can also do this later, in Settings > Game.",
  how: () =>
    "Android asks which folder this app may read. Open the menu at the top left, choose BrawlOnline, then " +
    '"Use this folder" and "Allow".',
  untouched: () => "The old app keeps all of its data. Nothing that is already here is replaced.",
  choose: () => "Choose folder",
  chooseAnother: () => "Choose another folder",
  later: () => "Not now",
  cancel: () => "Cancel",
  close: () => "Close",
  name: (part: OldAppPart) => NAMES[part],
  amount: (part: OldAppPart, count: number, bytes: number) =>
    part === "settings"
      ? "Only what you have not set here"
      : part === "signIn"
      ? `${count} ${count === 1 ? "account" : "accounts"}`
      : `${files(count)}, ${size(bytes)}`,
  discWarning: (bytes: number, free: number | null) =>
    `This takes another ${size(bytes)}${
      free == null ? "" : ` of the ${size(free)} that are free`
    }. The app can't start ` +
    "the game from these files: it needs your disc image (ISO), which you choose in Settings > Game. Only copy them if " +
    "you have no other copy.",
  missing: (parts: OldAppPart[]) => `Not in this folder: ${parts.map((part) => NAMES[part].toLowerCase()).join(", ")}.`,
  whyMissing: () =>
    "The old app does not show them to other apps. An update of the old app would have to. Until then, sign in " +
    "again and set them up here, or choose a folder that you copied them to.",
  bring: () => "Bring over",
  working: () => "Keep the app open until this is done.",
  stopped: () => "Stopped. What came over stays. Start again to go on from there.",
  doneTitle: () => "Data from the old app",
  result: (part: OldAppPart, done: number, kept: number, failed: number) => {
    const words = [
      ...(done > 0 ? [`${done} brought over`] : []),
      ...(kept > 0 ? [`${kept} already here`] : []),
      ...(failed > 0 ? [`${failed} could not be brought over`] : []),
    ];
    return `${NAMES[part]}: ${words.length > 0 ? words.join(", ") : "nothing new"}`;
  },
  restart: () => "To finish signing in, close the app from the recent apps and open it again.",
  failed: (why: string) => `The data could not be brought over: ${why}`,
};
