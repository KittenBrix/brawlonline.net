// @vitest-environment jsdom
// The parts of the page for a Dolphin in the Tauri apps: only where one was built in (bootstrap.hasDolphin).
import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

const part = vi.hoisted(() => (name: string) => () => <i data-testid={name} />);

vi.mock("@/pages/settings/dolphin_settings/dolphin_settings", () => ({
  DolphinConfigureRow: part("configure"),
  PlaybackDolphinGroup: part("playback"),
  DolphinAdvancedGroup: part("advanced"),
}));
vi.mock("@/pages/settings/addons_settings/addons_settings", () => ({ BrawlbackGroup: part("brawlback") }));
vi.mock("@/pages/settings/game_settings/play_project_plus_with_setting", () => ({
  PlayProjectPlusWithSetting: part("play-with"),
}));
vi.mock("@/pages/settings/game_settings/input_display_setting", () => ({ InputDisplaySetting: part("input-display") }));
vi.mock("@/pages/settings/game_settings/fork_game_settings", () => ({ ForkGameSettingRows: part("fork-rows") }));
vi.mock("@/pages/play/play_page", () => ({ PlayPage: part("play") }));
vi.mock("@/pages/home/mods/mods_controller_menu", () => ({ ModsControllerMenu: part("controller") }));
vi.mock("@/lib/hooks/use_phone_layout", () => ({ usePhoneLayout: () => true }));
vi.mock("../page_slot", () => ({ PageSlot: ({ children }: { children: React.ReactNode }) => <>{children}</> }));
vi.mock("./game_client_setting", () => ({ GameClientSetting: part("game-client") }));
vi.mock("./old_app_import", () => ({ OldAppSetting: part("old-app") }));

afterEach(cleanup);

/** What there is of it all, in an app that says `bootstrap` of itself. */
async function shown(bootstrap: object) {
  cleanup();
  vi.resetModules();
  Object.assign(window, { launcher: { bootstrap: { isAndroid: true, ...bootstrap } } });
  const parts = await import("./settings_parts");
  const { PlayPage } = await import("../tauri/play_page");
  const page = render(
    <>
      <parts.DolphinConfigureRow dolphinType={0 as never} />
      <parts.PlaybackDolphinGroup />
      <parts.DolphinAdvancedGroup dolphinType={0 as never} />
      <parts.PlayProjectPlusWithSetting />
      <parts.BrawlbackGroup />
      <parts.InputDisplaySetting />
      <PlayPage />
    </>,
  );
  return page.queryAllByTestId(/./).map((e) => e.dataset.testid);
}

const ALWAYS = ["input-display", "fork-rows", "game-client"];

it("an app without a Dolphin has none of them", async () => {
  expect(await shown({ isTauriMobile: true })).toEqual([...ALWAYS, "old-app", "play"]);
  expect(await shown({ isTauriMobile: true, isIos: true })).toEqual([...ALWAYS, "play"]);
});

it("one with a Dolphin has its settings, but no other program to run", async () => {
  const dolphin = ["configure", "playback", "play-with"];
  expect(await shown({ isTauriMobile: true, hasDolphin: true })).toEqual([
    ...dolphin,
    ...ALWAYS,
    "old-app",
    "play",
    "controller",
  ]);
});
