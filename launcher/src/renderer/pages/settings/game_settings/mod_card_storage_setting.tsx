// Settings > Game > "Game SD cards" (Android): where the online plugin goes on a built-in game's card (settings
// `modCardStorage`, settings/types.ts), and the button that opens the folder of the cards, where old ones can be
// deleted by hand. The desktop keeps a copy of each card, as before the setting, and does not show it.
import Button from "@mui/material/Button";
import FormControlLabel from "@mui/material/FormControlLabel";
import Radio from "@mui/material/Radio";
import RadioGroup from "@mui/material/RadioGroup";
import Tooltip from "@mui/material/Tooltip";

import { openGameFolder } from "@/lib/games/use_games";
import { useModCardStorage } from "@/lib/hooks/use_settings";
import { useToasts } from "@/lib/hooks/use_toasts";

import { SettingItem } from "../setting_item_section";
import { GameSettingsMessages as Messages } from "./game_settings.messages";

/** `openGameFolder` with no game: the folder all the cards are in. */
const CARDS_FOLDER = "";

export const ModCardStorageSetting = ({ disabled }: { disabled?: boolean }) => {
  const [value, setValue] = useModCardStorage();
  const { showError } = useToasts();
  return (
    <SettingItem name={Messages.modCardStorage()} description={Messages.modCardStorageDescription()}>
      <Tooltip title={disabled ? Messages.closeDolphinToChange() : ""} placement="bottom-start">
        <RadioGroup value={value ?? "inPlace"} onChange={(_e, v) => void setValue(v === "copy" ? "copy" : "inPlace")}>
          <FormControlLabel
            value="inPlace"
            disabled={disabled}
            control={<Radio />}
            label={Messages.modCardStorageInPlace()}
          />
          <FormControlLabel
            value="copy"
            disabled={disabled}
            control={<Radio />}
            label={Messages.modCardStorageCopy()}
          />
        </RadioGroup>
      </Tooltip>
      <Button
        variant="outlined"
        size="small"
        sx={{ mt: 1 }}
        onClick={() => openGameFolder(CARDS_FOLDER).catch((err) => showError(err))}
      >
        {Messages.openCardsFolder()}
      </Button>
    </SettingItem>
  );
};
