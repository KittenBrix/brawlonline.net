// no_profiles.ts - the Skins page's profiles are only on the desktop and the Tauri apps. Without an answer here every
// zip or json you import fails, cause the page asks first if its a profile.
import { ipc_profilesLook, ipc_profilesState } from "../profiles/ipc";

export function setupNoProfiles() {
  ipc_profilesState.main!.handle(async () => ({ current: "", profiles: [] }));
  ipc_profilesLook.main!.handle(async () => ({ profile: null }));
}
