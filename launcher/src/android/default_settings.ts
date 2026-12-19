// default_settings.ts - src/settings/default_settings.ts for the Android app (ANDROID.md): the same defaults, with the
// phone's folders. The app keeps only what was changed (LauncherSettings.java); the shim merges it over these.
import { INPUT_DELAY_NORMAL } from "@common/input_delay";
import { DEFAULT_INPUT_DISPLAY } from "@common/input_display";
import { DEFAULT_QUICK_CHAT } from "@common/quick_chat";

import type { AppSettings } from "../settings/types";
import { desktopDefaultSettings } from "./desktop_defaults";

export function androidDefaultSettings(paths: { replays: string; disc?: string }): AppSettings {
  return {
    accounts: {
      activeId: null,
      list: [],
    },
    settings: {
      // The desktop's defaults first, so a setting it adds has one here too (desktop_defaults.ts).
      ...desktopDefaultSettings,
      // The disc SetupActivity imported (its extracted files): the launcher's "has a disc".
      isoPath: paths.disc || null,
      rootSlpPath: paths.replays,
      enableNetplayReplays: true,
      useMonthlySubfolders: true,
      extraSlpPaths: [],
      launchGameOnPlay: true,
      // BrawlOnline carries Dolphin; EmissaryRecomp is the add-on it downloads (Settings > Add-ons), as on the desktop.
      playProjectPlusWith: "dolphin",
      onlineGame: "pplus",
      // As the desktop: a newer EmissaryRecomp pack downloads by itself (on Wi-Fi; LauncherGame.java), and Play takes it.
      emissaryAutoUpdate: true,
      // Brawlback's Dolphin is a desktop program: no crossplay search and no Brawlback button on a phone.
      brawlbackCrossplay: false,
      hideBrawlbackOnHome: true,
      howToPlayAsked: false,
      brawlbackDelay: null,
      brawlbackBuffer: null,
      brawlbackMaxPing: 150,
      // As the desktop: Settings > Game > Input Delay sets it, and the game takes it from there (game_settings.ts).
      inputDelay: INPUT_DELAY_NORMAL,
      matchMobile: true,
      // A phone's space: the plugin goes on the downloaded card (settings/types.ts).
      modCardStorage: "inPlace",
      offlineInputDelay: true,
      lastOnlineInputDelay: null,
      matchOfflineSplit: false,
      enableMusic: true,
      backgroundAudio: false,
      disableChat: false,
      quickChat: [...DEFAULT_QUICK_CHAT],
      potatoMode: false,
      disableScreenShake: false,
      redFlashLCancel: false,
      enableStreamGames: true,
      netplayNetwork: "",
      closeDolphinAfterSpectating: true,
      inputDisplay: DEFAULT_INPUT_DISPLAY,
      clipOnLrz: false,
      clipHotkeys: [],
      disableHighlightDetection: true,
      clipsFolder: null,
      clipResolution: 720,
      favoriteHighlights: [],
      manualClips: [],
      autoUpdateLauncher: false,
      hardwareAcceleration: true,
      netplayDolphinPath: null,
      playbackDolphinPath: null,
      gameFilesFolder: null,
      mainFolder: null,
      enableRankDisplay: true,
      notificationSounds: true,
      notificationVolume: 15,
      // Twice the desktop's size: at 100 % a phone's text is too small to read (viewport.ts).
      interfaceZoom: 200,
      themeColor: null,
      launcherFont: "game",
      discordActivity: false,
      discordShowPlayers: false,
      discordButtons: false,
    },
  };
}

/** `stored` (the app's saved changes: root keys, and `settings`) over the defaults. */
export function mergeSettings(defaults: AppSettings, stored: any): AppSettings {
  if (!stored || typeof stored !== "object") return defaults;
  const merged: any = { ...defaults, ...stored };
  merged.settings = { ...defaults.settings, ...(stored.settings || {}) };
  return merged as AppSettings;
}
