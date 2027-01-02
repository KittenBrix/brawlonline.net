// @vitest-environment jsdom
// The Tauri Android app's logo: it asks the app's own updater, and says what that answered.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const { updateDolphin, showInfo, showError, checkAppUpdate, checkForAppUpdates } = vi.hoisted(() => {
  const all = {
    updateDolphin: vi.fn(async () => undefined),
    showInfo: vi.fn(),
    showError: vi.fn(),
    checkAppUpdate: vi.fn(),
    checkForAppUpdates: vi.fn(),
  };
  (window as unknown as { launcher: unknown }).launcher = {
    bootstrap: { isAndroid: true, isTauriMobile: true },
    engines: { checkAppUpdate: all.checkAppUpdate },
    common: { checkForAppUpdates: all.checkForAppUpdates },
  };
  return all;
});

// (Upstream's module brings in the whole page.)
vi.mock("@/app/shell/sidebar", () => {
  const none = () => null;
  return {
    AdminButton: none,
    LogoButton: none,
    NavLink: none,
    PlayDialogs: none,
    SetupStatus: none,
    Sidebar: none,
    Tools: none,
    TournamentsLink: none,
    useNavIndicator: none,
    useShownPages: none,
  };
});
vi.mock("@/app/header/user_menu/user_menu", () => ({ UserMenu: () => null }));
vi.mock("@/app/shell/queue_box", () => ({ QueueBox: () => null }));
vi.mock("@/components/social/notifications_menu", () => ({ NotificationsBell: () => null }));
vi.mock("@/lib/emissary/use_emissary_hint", () => ({ useEmissaryHintGlows: () => false }));
vi.mock("@/lib/dolphin/use_dolphin_actions", () => ({ useDolphinActions: () => ({ updateDolphin }) }));
vi.mock("@/lib/hooks/use_account", () => ({ useAccount: () => null }));
vi.mock("@/lib/hooks/use_login_modal", () => ({ useLoginModal: () => vi.fn() }));
vi.mock("@/lib/hooks/use_settings_modal", () => ({ useSettingsModal: () => ({ open: vi.fn() }) }));
vi.mock("@/lib/hooks/use_toasts", () => ({ useToasts: () => ({ showInfo, showError }) }));
vi.mock("@/services", () => ({ useServices: () => ({ dolphinService: {} }) }));

import { LogoButton } from "./sidebar";

beforeEach(() => {
  render(<LogoButton folded={false} />);
});
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const press = () => fireEvent.click(screen.getByTestId("sidebar-logo"));

it("says when no newer release is out, and looks at the game's files again", async () => {
  checkAppUpdate.mockResolvedValue({ found: false, message: null });
  press();
  await waitFor(() => expect(updateDolphin).toHaveBeenCalled());
  expect(showInfo).toHaveBeenCalledTimes(1);
  // Upstream's updater is idle here, and would say so whatever is out.
  expect(checkForAppUpdates).not.toHaveBeenCalled();
});

it("leaves a newer release to the app's own question", async () => {
  checkAppUpdate.mockResolvedValue({ found: true, message: null });
  press();
  await waitFor(() => expect(screen.getByTestId("sidebar-logo")).not.toHaveProperty("disabled", true));
  expect(checkAppUpdate).toHaveBeenCalledTimes(1);
  expect(showInfo).not.toHaveBeenCalled();
  expect(updateDolphin).not.toHaveBeenCalled();
});

it("says why it could not look, not that there is none", async () => {
  checkAppUpdate.mockResolvedValue({ found: false, message: "No connection" });
  press();
  await waitFor(() => expect(showError).toHaveBeenCalledWith("No connection"));
  expect(showInfo).not.toHaveBeenCalled();
});
