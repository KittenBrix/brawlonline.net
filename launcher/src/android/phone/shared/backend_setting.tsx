// backend_setting.tsx - Settings > Game on Android: the switch to the desktop's own backend (desktop_backend.ts). Not
// shown in a build without it.
import MemoryOutlinedIcon from "@mui/icons-material/MemoryOutlined";
import React from "react";

import { useToasts } from "@/lib/hooks/use_toasts";
import { SettingToggle } from "@/pages/settings/settings_kit";

import type { BackendSwitch } from "../../desktop_backend";
import { callApp } from "../../electron_shim";
import { PhoneMessages as Messages } from "./phone.messages";

export const BackendSettingRow = ({ disabled }: { disabled?: boolean }) => {
  const [state, setState] = React.useState<BackendSwitch | null>(null);
  const { showError } = useToasts();
  React.useEffect(() => {
    callApp("android:backend", {}).then(setState, () => undefined);
  }, []);
  if (!state?.available) {
    return null;
  }
  // (The app starts anew at once: there is nothing to show but a refusal.)
  const change = (on: boolean) => {
    callApp("android:backend", { on }).catch(showError);
  };
  return (
    <SettingToggle
      value={state.on}
      onChange={change}
      disabled={disabled}
      icon={<MemoryOutlinedIcon />}
      label={Messages.desktopBackend()}
      description={
        state.problem
          ? `${Messages.desktopBackendDescription()} (${state.problem})`
          : Messages.desktopBackendDescription()
      }
    />
  );
};
