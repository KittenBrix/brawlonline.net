// settings_parts.tsx - the parts of Settings that a phone has another of, or none (README.md beside this file). The
// phone bundles use this module wherever the app imports one of the five modules below; this file's own imports of them
// are upstream's.
import type React from "react";

import { useDolphinStore } from "@/lib/dolphin/use_dolphin_store";
import { BrawlbackGroup as UpstreamBrawlbackGroup } from "@/pages/settings/addons_settings/addons_settings";
import * as dolphin from "@/pages/settings/dolphin_settings/dolphin_settings";
import { ForkGameSettingRows } from "@/pages/settings/game_settings/fork_game_settings";
import { GameSettingsMessages } from "@/pages/settings/game_settings/game_settings.messages";
import { InputDisplaySetting as UpstreamInputDisplaySetting } from "@/pages/settings/game_settings/input_display_setting";
import { PlayProjectPlusWithSetting as UpstreamPlayWith } from "@/pages/settings/game_settings/play_project_plus_with_setting";
import * as kit from "@/pages/settings/settings_kit";

import { GameClientSetting } from "./game_client_setting";
import { OldAppSetting } from "./old_app_import";

// Everything else those modules export, as it is (a module's own export wins over a star export).
/* eslint-disable import/export */
export * from "@/pages/settings/addons_settings/addons_settings";
export * from "@/pages/settings/dolphin_settings/dolphin_settings";
export * from "@/pages/settings/game_settings/input_display_setting";
export * from "@/pages/settings/game_settings/play_project_plus_with_setting";
export * from "@/pages/settings/settings_kit";

const PHONE = window.launcher?.bootstrap?.isAndroid === true;
/** The Tauri apps have no Dolphin (EmissaryRecomp is their game, Brawlback is a Dolphin): their settings are left out there. */
const NO_DOLPHIN = window.launcher?.bootstrap?.isTauriMobile === true;
/** A part without its place there (it renders nothing), as it is elsewhere. */
const unlessNoDolphin = <T,>(part: T): T => (NO_DOLPHIN ? ((() => null) as unknown as T) : part);

export const DolphinConfigureRow = unlessNoDolphin(dolphin.DolphinConfigureRow);
export const PlaybackDolphinGroup = unlessNoDolphin(dolphin.PlaybackDolphinGroup);
export const DolphinAdvancedGroup = unlessNoDolphin(dolphin.DolphinAdvancedGroup);
export const PlayProjectPlusWithSetting = unlessNoDolphin(UpstreamPlayWith);
export const BrawlbackGroup = unlessNoDolphin(UpstreamBrawlbackGroup);

/** The last row of Settings > Game: this app's own settings go under it. */
export const InputDisplaySetting = () => {
  const gameOpen = useDolphinStore((store) => store.netplayOpened);
  return (
    <>
      <UpstreamInputDisplaySetting />
      {PHONE && <ForkGameSettingRows disabled={gameOpen} />}
      {/* The Tauri apps' game clients and their versions (game_client_setting.tsx); the old Android app has Dolphin only. */}
      {NO_DOLPHIN && <GameClientSetting />}
      {/* Android's (old_app_import.tsx): iOS has no old app. */}
      {NO_DOLPHIN && window.launcher.bootstrap.isIos !== true && <OldAppSetting />}
    </>
  );
};

/** Without "sound in the background" (a window out of focus): a phone's game in the background is paused. */
export const SettingToggle = (props: React.ComponentProps<typeof kit.SettingToggle>) =>
  PHONE && props.label === GameSettingsMessages.backgroundAudio() ? null : <kit.SettingToggle {...props} />;

/** Without the choice between Dolphin and EmissaryRecomp where there is no Dolphin (emissary_setting_view.tsx). */
export const SettingRow = (props: React.ComponentProps<typeof kit.SettingRow>) =>
  NO_DOLPHIN && props.testId === "emissary-play-with" ? null : <kit.SettingRow {...props} />;
