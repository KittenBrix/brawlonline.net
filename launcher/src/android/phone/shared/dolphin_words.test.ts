// @vitest-environment jsdom
// The game's own exit codes in the phone apps: what is said for each, in the words of the app it is.
import { beforeEach, describe, expect, it, vi } from "vitest";

const bootstrap = (more: object) => {
  vi.resetModules();
  (window as unknown as { launcher: unknown }).launcher = { bootstrap: { isAndroid: true, ...more } };
};

describe("the game's exit codes on a phone", () => {
  beforeEach(() => bootstrap({ isTauriMobile: true }));

  it("tells of a lost graphics device and of no graphics, and of no other code of the game's", async () => {
    const { handleDolphinExitCode } = await import("@/lib/dolphin/handle_dolphin_exit_code");
    expect(handleDolphinExitCode(0x4c)).toBeTruthy();
    expect(handleDolphinExitCode(0x4d)).toBeTruthy();
    expect(handleDolphinExitCode(0xa0)).toBeTruthy();
    for (const quiet of [null, 0, 1, 0x89]) {
      expect(handleDolphinExitCode(quiet)).toBeUndefined();
    }
  });

  it("offers no Dolphin or driver, and names each system's own graphics", async () => {
    const android = (await import("./dolphin_words")).HandleDolphinExitCodeMessages;
    expect(android.emissaryNoGraphicsApi("Vulkan")).toContain("Vulkan");
    expect(android.emissaryNoGraphicsApi("Vulkan")).not.toContain("Dolphin");
    expect(android.emissaryGraphicsDeviceLost()).not.toContain("driver");
    bootstrap({ isTauriMobile: true, isIos: true });
    const ios = (await import("./dolphin_words")).HandleDolphinExitCodeMessages;
    expect(ios.emissaryNoGraphicsApi("Vulkan")).toContain("Metal");
  });

  it("keeps upstream's words in the app that has a Dolphin", async () => {
    bootstrap({});
    const upstream = (await import("@/lib/dolphin/handle_dolphin_exit_code.messages")).HandleDolphinExitCodeMessages;
    const { HandleDolphinExitCodeMessages } = await import("./dolphin_words");
    expect(HandleDolphinExitCodeMessages.emissaryNoGraphicsApi("Vulkan")).toBe(
      upstream.emissaryNoGraphicsApi("Vulkan"),
    );
  });
});
