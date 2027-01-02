// controller_mode.ts - what controller mode asks the app (src/main/ipc.ts setControllerMode; on the desktop
// src-tauri/app/src/gamecube_adapter.rs answers). The web view reads the controllers itself; here it only hears whether
// a game, a replay or a spectated game is open, so that no controller moves the launcher behind it.
import { gameOpenNow, useDolphinStore } from "@/lib/dolphin/use_dolphin_store";

import { ipc_controllerStateEvent, ipc_setControllerMode } from "../main/ipc";
import type { ControllerState } from "../main/types";

export function setupControllerMode() {
  const state = (): ControllerState => ({
    gameOpen: gameOpenNow(),
    adapter: "none",
    controllers: 0,
    buttons: 0,
    stickX: 0,
    stickY: 0,
  });
  let on = false;
  let told = gameOpenNow();
  useDolphinStore.subscribe(() => {
    const now = gameOpenNow();
    if (now !== told) {
      told = now;
      if (on) {
        void ipc_controllerStateEvent.main!.trigger(state());
      }
    }
  });
  ipc_setControllerMode.main!.handle(async (mode) => {
    on = mode.on;
    return state();
  });
}
