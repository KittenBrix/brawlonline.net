// Settings > Game > "Game SD cards" (Android): where the online plugin goes on a built-in game's card (settings
// `modCardStorage`, settings/types.ts), and the button that opens the folder of the cards, where old ones can be
// deleted by hand. The desktop keeps a copy of each card, as before the setting, and does not show it.
import FolderOpenOutlinedIcon from "@mui/icons-material/FolderOpenOutlined";
import SdCardOutlinedIcon from "@mui/icons-material/SdCardOutlined";

import { openGameFolder } from "@/lib/games/use_games";
import { useModCardStorage } from "@/lib/hooks/use_settings";
import { useToasts } from "@/lib/hooks/use_toasts";

import { SettingActions, SettingBlock, SettingButton, SettingRow } from "../settings_kit";
import { ForkGameSettingsMessages as ForkMessages } from "./fork_game_settings.messages";
import { GameSettingsMessages } from "./game_settings.messages";

const Messages = { ...GameSettingsMessages, ...ForkMessages };

/** `openGameFolder` with no game: the folder all the cards are in. */
const CARDS_FOLDER = "";

export const ModCardStorageSetting = ({ disabled }: { disabled?: boolean }) => {
  const [value, setValue] = useModCardStorage();
  const { showError } = useToasts();
  const current = value === "copy" ? "copy" : "inPlace";
  // The two choices are long sentences: one under the other, the panel's width, not side by side at the right.
  const choice = (id: "inPlace" | "copy", label: string) => (
    <SettingButton
      key={id}
      kind={current === id ? "main" : undefined}
      disabled={disabled}
      role="radio"
      aria-checked={current === id}
      onClick={() => current !== id && void setValue(id)}
      data-testid={`mod-card-storage-${id}`}
      // A sentence: it wraps inside the panel (the button's own look is one line).
      style={{
        whiteSpace: "normal",
        height: "auto",
        minHeight: 30,
        padding: "6px 12px",
        textAlign: "left",
        maxWidth: "100%",
      }}
    >
      {label}
    </SettingButton>
  );
  return (
    <SettingRow
      icon={<SdCardOutlinedIcon />}
      label={Messages.modCardStorage()}
      description={Messages.modCardStorageDescription()}
      disabled={disabled}
      tooltip={disabled ? Messages.closeDolphinToChange() : undefined}
      below={
        <>
          <SettingBlock stack={true}>
            <div role="radiogroup" aria-label={Messages.modCardStorage()} style={{ display: "grid", gap: 6 }}>
              {choice("inPlace", Messages.modCardStorageInPlace())}
              {choice("copy", Messages.modCardStorageCopy())}
            </div>
          </SettingBlock>
          <SettingActions>
            <SettingButton
              startIcon={<FolderOpenOutlinedIcon />}
              onClick={() => openGameFolder(CARDS_FOLDER).catch((err) => showError(err))}
            >
              {Messages.openCardsFolder()}
            </SettingButton>
          </SettingActions>
        </>
      }
    />
  );
};
