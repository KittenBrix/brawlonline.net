import type { ModsState } from "@dolphin/mods/types";
import { useEffect, useState } from "react";

import { useToasts } from "@/lib/hooks/use_toasts";
import { useServices } from "@/services";

import { ControllerMenu } from "./controller_menu";

/**
 * The Games page's controller menu where another page has its header (Play, on a phone): the same menu, kept up to
 * date with the controller state by itself. Nothing until the state is read.
 */
export const ModsControllerMenu = () => {
  const { modsService } = useServices();
  const { showError } = useToasts();
  const [state, setState] = useState<ModsState | null>(null);
  useEffect(() => {
    let alive = true;
    void modsService
      .getState()
      .then((s) => alive && setState(s))
      .catch(() => undefined);
    const stop = modsService.onEvent((event) => {
      if (event.type === "state") {
        setState(event.state);
      }
    });
    return () => {
      alive = false;
      stop();
    };
  }, [modsService]);
  if (!state) {
    return null;
  }
  return (
    <ControllerMenu
      controller={state.controller}
      controllers={state.controllers}
      input={state.status?.input}
      gameWants={null}
      onChange={(controller) => void modsService.setController(controller).catch(showError)}
      onConfigure={() => void modsService.configureControllers().catch(showError)}
      onOpen={() => void modsService.refreshControllers().catch(() => undefined)}
    />
  );
};
