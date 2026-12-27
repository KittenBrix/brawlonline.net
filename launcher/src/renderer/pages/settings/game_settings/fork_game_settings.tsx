// Settings > Game: the fork's own rows, at the end of upstream's Game group (game_settings.tsx renders this in one
// line, so an upstream change to that file merges cleanly). "Game SD cards" on the old Android app (not the Tauri apps); "Match with mobile
// players" everywhere.
import PhoneAndroidOutlinedIcon from "@mui/icons-material/PhoneAndroidOutlined";

import { useMatchMobile } from "@/lib/hooks/use_settings";

import { SettingToggle } from "../settings_kit";
import { ForkGameSettingsMessages as Messages } from "./fork_game_settings.messages";
import { ModCardStorageSetting } from "./mod_card_storage_setting";

export const ForkGameSettingRows = ({ disabled }: { disabled?: boolean }) => {
  const [matchMobile, setMatchMobile] = useMatchMobile();
  return (
    <>
      {window.launcher?.bootstrap?.isAndroid && !window.launcher.bootstrap.isTauriMobile && (
        <ModCardStorageSetting disabled={disabled} />
      )}
      {/* Changes a running game's next search too (matchmaking-settings.json). */}
      <SettingToggle
        value={matchMobile}
        onChange={(checked) => setMatchMobile(checked)}
        icon={<PhoneAndroidOutlinedIcon />}
        label={Messages.matchMobile()}
        description={Messages.matchMobileDescription()}
      />
    </>
  );
};
