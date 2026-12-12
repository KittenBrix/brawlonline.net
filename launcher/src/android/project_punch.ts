// project_punch.ts - Project Punch (Settings > Add-ons; dolphin/project_punch) on Android: the desktop's own
// ProjectPunch in the page, its card a copy of the phone's Project+ card (the online plugin taken off it, as the
// desktop's writeFiles does), played in Dolphin from P+'s Offline Launcher (LauncherGame.java
// android:playProjectPunch). Its release comes from GitHub through the app (LauncherHttp.java: GitHub's downloads
// send no CORS headers).
import electronLog from "electron-log";

import { otherProjectPlusBuild } from "../dolphin/install/pplus_builds";
import {
  ipc_projectPunchCancel,
  ipc_projectPunchGetState,
  ipc_projectPunchInstall,
  ipc_projectPunchPlay,
  ipc_projectPunchRemove,
  ipc_projectPunchState,
} from "../dolphin/project_punch/ipc";
import {
  PROJECT_PUNCH_FOLDER,
  ProjectPunch,
  ProjectPunchCancelled,
} from "../dolphin/project_punch/project_punch";
import { callApp } from "./electron_shim";
import { appPaths, gameRunning } from "./game";

const log = electronLog.scope("project_punch");

let store: ProjectPunch | null = null;
function projectPunch(): ProjectPunch {
  if (!store) {
    const paths = appPaths();
    store = new ProjectPunch({
      root: `${paths.data}/${PROJECT_PUNCH_FOLDER}`,
      sourceCard: () => paths.card,
      pplusRelease: () => paths.pplusRelease,
      otherPPlusBuild: otherProjectPlusBuild,
      log: (message) => log.warn(message),
      onChange: (state) => {
        void ipc_projectPunchState
          .main!.trigger(state)
          .catch((err: unknown) => log.error(err));
      },
    });
  }
  return store;
}

ipc_projectPunchGetState.main!.handle(async ({ refresh }) =>
  projectPunch().state({ refresh })
);

ipc_projectPunchInstall.main!.handle(async () => {
  try {
    return { ok: true as const, state: await projectPunch().install() };
  } catch (err) {
    return {
      ok: false as const,
      cancelled: err instanceof ProjectPunchCancelled,
      message: err instanceof Error ? err.message : String(err),
    };
  }
});

ipc_projectPunchCancel.main!.handle(async () => {
  projectPunch().cancel();
  return { success: true };
});

ipc_projectPunchRemove.main!.handle(async () => {
  await projectPunch().remove();
  return { success: true };
});

ipc_projectPunchPlay.main!.handle(async () => {
  const pp = projectPunch();
  const card = await pp.cardForPlay();
  await callApp("android:playProjectPunch", { card });
  pp.setRunning(true);
  // Its card stays as it is while the game runs (the desktop hears Dolphin close; here the app's game is watched).
  const watch = setInterval(() => {
    if (!gameRunning()) {
      clearInterval(watch);
      pp.setRunning(false);
    }
  }, 3000);
  // Always Dolphin here: the desktop plays it where Play plays (Settings > Game, "Play Project+ with"), and the app has
  // no EmissaryRecomp start for Project Punch's own card yet (no emissaryFallback: nothing in it names that reason).
  return {};
});
