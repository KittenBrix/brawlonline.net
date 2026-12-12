// Settings > Game > "Game SD cards" (Android): where the online plugin goes on a built-in game's card (settings
// `modCardStorage`, settings/types.ts), and the button that opens the folder of the cards, where old ones can be
// deleted by hand. The desktop keeps a copy of each card, as before the setting, and does not show it.
import FolderOpenOutlinedIcon from "@mui/icons-material/FolderOpenOutlined";
import SdCardOutlinedIcon from "@mui/icons-material/SdCardOutlined";

import { openGameFolder } from "@/lib/games/use_games";
import { useModCardStorage } from "@/lib/hooks/use_settings";
import { useToasts } from "@/lib/hooks/use_toasts";

import { SettingButton, SettingRow, SettingSegmented } from "../settings_kit";
import { GameSettingsMessages as Messages } from "./game_settings.messages";

/** `openGameFolder` with no game: the folder all the cards are in. */
const CARDS_FOLDER = "";

export const ModCardStorageSetting = ({ disabled }: { disabled?: boolean }) => {
  const [value, setValue] = useModCardStorage();
  const { showError } = useToasts();
  return (
    <SettingRow
      icon={<SdCardOutlinedIcon />}
      label={Messages.modCardStorage()}
      description={Messages.modCardStorageDescription()}
      disabled={disabled}
      tooltip={disabled ? Messages.closeDolphinToChange() : undefined}
      below={
        <SettingButton
          startIcon={<FolderOpenOutlinedIcon />}
          onClick={() => openGameFolder(CARDS_FOLDER).catch((err) => showError(err))}
        >
          {Messages.openCardsFolder()}
        </SettingButton>
      }
    >
      <SettingSegmented
        value={value ?? "inPlace"}
        disabled={disabled}
        aria-label={Messages.modCardStorage()}
        options={[
          { value: "inPlace", label: Messages.modCardStorageInPlace() },
          { value: "copy", label: Messages.modCardStorageCopy() },
        ]}
        onChange={(v) => void setValue(v === "copy" ? "copy" : "inPlace")}
      />
    </SettingRow>
  );
};
