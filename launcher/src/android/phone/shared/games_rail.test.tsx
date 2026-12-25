// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { setGamesListOpen, setOfflineGamesShown } from "@/app/shell/rail_slot";
import type { GamesRailProps } from "@/pages/home/mods/games_rail";

import { GamesRail } from "./games_rail";

// Read when the wrapper is (hoisted over the imports): which app it is, and that the phone is held upright.
vi.hoisted(() => {
  (window as unknown as { launcher: unknown }).launcher = { bootstrap: { isAndroid: true } };
});
vi.mock("@/lib/hooks/use_phone_layout", () => ({ usePhoneLayout: () => true }));

const game = (id: string, name: string) =>
  ({ key: id, name, build: { id }, pplus: false, inQueue: 0, inGame: 0, starred: false, lastPlayed: 0 } as never);

const draw = () => {
  const props: GamesRailProps = {
    items: [game("built", "Project+"), game("phone:1", "Melee")],
    pickedKey: null,
    coversUrl: null,
    order: "players",
    onOrder: vi.fn(),
    open: false,
    onToggle: vi.fn(),
    onPick: vi.fn(),
    onStar: vi.fn(),
    onPlayOffline: vi.fn(),
    onOpenFolder: vi.fn(),
    onDelete: vi.fn(),
    onRemove: vi.fn(),
    onAddBuild: vi.fn(),
    onAddFolder: vi.fn(),
  };
  render(
    <MemoryRouter>
      <GamesRail {...props} />
    </MemoryRouter>,
  );
  return props;
};

afterEach(cleanup);

beforeEach(() => {
  setOfflineGamesShown(false);
  setGamesListOpen(true);
});

it("shows only while the Mods button has it open", () => {
  setGamesListOpen(false);
  draw();
  expect(screen.queryByTestId("games-rail")).toBeNull();
});

it("lists the page's games, and picks one", () => {
  const props = draw();
  expect(screen.queryByText("Melee")).toBeNull();
  fireEvent.click(screen.getByText("Project+"));
  expect(props.onPick).toHaveBeenCalledOnce();
  expect(props.onPlayOffline).not.toHaveBeenCalled();
  expect(screen.queryByTestId("games-rail")).toBeNull();
});

it("lists the added games apart, and plays one offline with a tap", () => {
  setOfflineGamesShown(true);
  const props = draw();
  expect(screen.queryByText("Project+")).toBeNull();
  fireEvent.click(screen.getByText("Melee"));
  expect(props.onPlayOffline).toHaveBeenCalledOnce();
  expect(props.onPick).not.toHaveBeenCalled();
});
