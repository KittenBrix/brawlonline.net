// @vitest-environment jsdom
// play_page.test.tsx - the Play page's controller menu is there at every width (README.md beside this file).
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { PlayPage } from "./play_page";

vi.mock("@/pages/play/play_page", () => ({
  PlayPage: () => <div className="play_page__head" />,
}));
vi.mock("@/pages/home/mods/mods_controller_menu", () => ({
  ModsControllerMenu: () => <span>controller menu</span>,
}));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it.each([490, 780, 1280])("the controller menu is in the page's head on a page %i wide", (width) => {
  vi.stubGlobal("launcher", { bootstrap: { isAndroid: true } });
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: width <= Number(/max-width: (\d+)px/.exec(query)?.[1]),
    media: query,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
    addListener: vi.fn(),
    removeListener: vi.fn(),
  }));
  render(<PlayPage />);
  expect(screen.getByText("controller menu").closest(".play_page__head")).not.toBeNull();
});
