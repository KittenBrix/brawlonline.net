import { describe, expect, it } from "vitest";

import { androidDefaultSettings } from "./default_settings";
import { desktopDefaultSettings } from "./desktop_defaults";

describe("the phone's default settings", () => {
  it("have every setting the desktop has, the phone's own values over the desktop's", () => {
    const phone = androidDefaultSettings({ replays: "/replays" }).settings as unknown as Record<string, unknown>;
    for (const key of Object.keys(desktopDefaultSettings)) {
      expect(phone, key).toHaveProperty(key);
    }
    expect(phone.rootSlpPath).toBe("/replays");
    expect(phone.interfaceZoom).toBe(200);
    expect(phone.autoUpdateLauncher).toBe(false);
  });

  it("read the desktop's defaults (default_settings.rs' golden test)", () => {
    expect(desktopDefaultSettings.launcherFont).toBe("game");
    expect(desktopDefaultSettings.interfaceZoom).toBe(100);
  });
});
