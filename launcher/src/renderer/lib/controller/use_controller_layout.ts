import { useControllerMode } from "./use_controller_mode";

/**
 * Whether the sidebar is controller mode's bar under the page. In the Android app only while a controller is there:
 * without one it keeps its usual layout, which a finger can use.
 */
export const useControllerLayout = (): boolean =>
  useControllerMode((s) => s.on && (window.launcher?.bootstrap?.isAndroid !== true || s.pad !== null));
