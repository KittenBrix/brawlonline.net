// api.ts - `window.launcher.engines`: the calls of ipc.ts for the page, which must not import the endpoints itself
// (renderer/lib/games_table.ts says why: the page would stay black).
import type {
  EngineDownload,
  EngineInstall,
  EnginePick,
  EnginesOutcome,
  EnginesState,
  OldAppFolder,
  OldAppPart,
  OldAppResult,
  OldAppState,
  PhoneAlert,
} from "./ipc";
import {
  ipc_checkAppUpdate,
  ipc_enginesCancel,
  ipc_enginesInstall,
  ipc_enginesLeavePreview,
  ipc_enginesList,
  ipc_enginesPin,
  ipc_enginesPreview,
  ipc_enginesProgress,
  ipc_enginesRefresh,
  ipc_enginesRevert,
  ipc_enginesSelect,
  ipc_enginesSideload,
  ipc_enginesUnpin,
  ipc_oldApp,
  ipc_oldAppPick,
  ipc_oldAppRun,
  ipc_phoneKeepOnline,
  ipc_phoneNotify,
  ipc_phoneNotifyPermission,
  ipc_phoneOnWifi,
} from "./ipc";

/** The answer of an endpoint. */
const call = async <I, O>(
  endpoint: { renderer: { trigger: (payload: I) => Promise<{ result: O }> } },
  payload: I,
): Promise<O> => (await endpoint.renderer.trigger(payload)).result;

export default {
  list: (): Promise<EnginesState> => call(ipc_enginesList, {}),
  select: (pick: EnginePick): Promise<EnginesOutcome> => call(ipc_enginesSelect, pick),
  preview: (pick: EnginePick): Promise<EnginesOutcome> => call(ipc_enginesPreview, pick),
  leavePreview: (): Promise<EnginesOutcome> => call(ipc_enginesLeavePreview, {}),
  revert: (pick: EnginePick): Promise<EnginesOutcome> => call(ipc_enginesRevert, pick),
  pin: (pick: EnginePick): Promise<EnginesOutcome> => call(ipc_enginesPin, pick),
  unpin: (pick: EnginePick): Promise<EnginesOutcome> => call(ipc_enginesUnpin, pick),
  install: (pick: EngineInstall): Promise<EnginesOutcome> => call(ipc_enginesInstall, pick),
  refresh: (): Promise<EnginesOutcome> => call(ipc_enginesRefresh, {}),
  progress: async (): Promise<EngineDownload | null> => (await call(ipc_enginesProgress, {})).download,
  checkAppUpdate: (): Promise<{ found: boolean; message: string | null }> => call(ipc_checkAppUpdate, {}),
  cancel: async (): Promise<void> => void (await call(ipc_enginesCancel, {})),
  sideload: (folder: boolean): Promise<EnginesOutcome> => call(ipc_enginesSideload, { folder }),
  notify: async (alert: PhoneAlert): Promise<void> => void (await call(ipc_phoneNotify, alert)),
  notifyPermission: async (): Promise<void> => void (await call(ipc_phoneNotifyPermission, {})),
  keepOnline: async (on: boolean): Promise<void> => void (await call(ipc_phoneKeepOnline, { on })),
  onWifi: async (): Promise<boolean> => (await call(ipc_phoneOnWifi, {})).wifi,
  oldApp: (): Promise<OldAppState> => call(ipc_oldApp, {}),
  oldAppPick: (): Promise<OldAppFolder> => call(ipc_oldAppPick, {}),
  oldAppRun: (parts: OldAppPart[]): Promise<OldAppResult> => call(ipc_oldAppRun, { parts }),
};
