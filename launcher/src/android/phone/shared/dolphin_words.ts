// dolphin_words.ts - what the app says when the netplay set-up or the game's graphics fail, in the Tauri apps: they have
// no Dolphin to find, close or play with instead, so a failed set-up is the download of Project+'s files, and there is no
// graphics driver to update. The phone bundles use this module wherever the app imports one of the three modules below (README.md beside this folder); this file's own imports of them are upstream's.
import { DolphinMessages as UpstreamDolphinMessages } from "@/lib/dolphin/dolphin.messages";
import { HandleDolphinExitCodeMessages as UpstreamExitCodeMessages } from "@/lib/dolphin/handle_dolphin_exit_code.messages";

import { InitializeAppMessages as UpstreamInitializeAppMessages } from "../../../renderer/initialize_app.messages";
import { PhoneMessages } from "./phone.messages";

const NO_DOLPHIN = window.launcher?.bootstrap?.isTauriMobile === true;
const own = NO_DOLPHIN ? { failedToInstallDolphin: () => PhoneMessages.gameFilesFailed() } : {};

export const DolphinMessages = { ...UpstreamDolphinMessages, ...own };
export const InitializeAppMessages = {
  ...UpstreamInitializeAppMessages,
  ...own,
};
export const HandleDolphinExitCodeMessages = {
  ...UpstreamExitCodeMessages,
  ...(NO_DOLPHIN
    ? {
        emissaryGraphicsDeviceLost: () => PhoneMessages.graphicsLost(),
        // (The caller names Vulkan, Android's. The game draws with Metal on iOS.)
        emissaryNoGraphicsApi: (api: string) =>
          PhoneMessages.noGraphics(window.launcher.bootstrap.isIos === true ? "Metal" : api),
      }
    : {}),
};
