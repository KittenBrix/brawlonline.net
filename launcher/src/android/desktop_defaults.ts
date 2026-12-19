// desktop_defaults.ts - the desktop's own default settings (default_settings.rs, read from the desktop's golden test of
// it), under the phone's: a setting the desktop adds has a default on the phone at once, instead of the Android bundle's
// type check stopping the automatic update until a person adds it (desktop 0.2.59's launcherFont, 0.2.62's holdToPause
// and disableAnimations). The phone's own values (its folders, its zoom, what it turns off) stay over these.
import golden from "../../src-tauri/crates/settings/tests/golden/default_settings.json";

import type { SettingsSchema } from "../settings/types";

// A new PC with nothing there: every setting at its default (rootSlpPath is a placeholder; the phone's folders replace it).
export const desktopDefaultSettings: SettingsSchema = JSON.parse(golden.cases[0].json).settings;
