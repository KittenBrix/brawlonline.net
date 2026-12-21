import { create } from "zustand";

// Big screen mode (Settings > Appearance > Controller-Focused Menu): the controller layout, and the launcher reading
// controllers at all. Off until the player turns it on; a choice saved earlier is kept.
const STORAGE_KEY = "SETTINGS_CONTROLLER_MODE";

const loadInitial = (): boolean => {
  try {
    return localStorage.getItem(STORAGE_KEY) === "true";
  } catch {
    return false;
  }
};

type ControllerModeStore = {
  enabled: boolean;
  setEnabled: (enabled: boolean) => void;
};

export const useSettingsControllerModeStore = create<ControllerModeStore>((set) => ({
  enabled: loadInitial(),
  setEnabled: (enabled) => {
    try {
      localStorage.setItem(STORAGE_KEY, enabled ? "true" : "false");
    } catch {
      // Ignore storage errors
    }
    set({ enabled });
  },
}));

export const useSettingsControllerMode = (): [boolean, (enabled: boolean) => void] => {
  const enabled = useSettingsControllerModeStore((s) => s.enabled);
  const setEnabled = useSettingsControllerModeStore((s) => s.setEnabled);
  return [enabled, setEnabled];
};

/** A controller is connected (useGamepadNav's reading: the web view's gamepads, or the app's own reader). */
export const useControllerConnectedStore = create<{ connected: boolean; setConnected: (connected: boolean) => void }>(
  (set) => ({
    connected: false,
    setConnected: (connected) => set((state) => (state.connected === connected ? state : { connected })),
  }),
);

/** Big screen mode is on: the launcher reads controllers (useGamepadNav) and can show the controller layout. */
export const useBigScreenMode = (): boolean => useSettingsControllerModeStore((s) => s.enabled);

/**
 * The controller layout (the bottom pill bar, the controller dialogs) is on: big screen mode is on and a controller is
 * connected. Without one the launcher keeps its usual layout (a phone's sidebar, the mouse and touch one).
 */
export const useControllerLayout = (): boolean => {
  const enabled = useSettingsControllerModeStore((s) => s.enabled);
  const connected = useControllerConnectedStore((s) => s.connected);
  return enabled && connected;
};
