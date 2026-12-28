// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { EngineDownload, EnginesOutcome, EnginesState } from "engines/ipc";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { GameClientSetting } from "./game_client_setting";

vi.mock("electron-log", () => ({ default: { error: vi.fn() } }));

const empty: EnginesState = {
  clients: [{ id: "emissary", name: "Emissary", usable: true, reason: null, installed: 0, selected: false }],
  versions: [],
  offers: [],
  linked: false,
  gameRunning: false,
  ready: true,
};
const offered: EnginesState = {
  ...empty,
  offers: [
    { backend: "emissary", version: "1.1.0", core: "0.2.77", preview: false, offlineOnly: false, bytes: 85_000_000 },
  ],
};
const download: EngineDownload = {
  backend: "emissary",
  version: "1.1.0",
  done: 10_000_000,
  total: 85_000_000,
  phase: "downloading",
};
const outcome = (state: EnginesState, extra: Partial<EnginesOutcome> = {}): EnginesOutcome => ({
  ok: true,
  message: null,
  state,
  ...extra,
});

const engines = {
  list: vi.fn(),
  refresh: vi.fn(),
  progress: vi.fn(),
  install: vi.fn(),
  cancel: vi.fn(),
};

/** Lets the answers come, and `ms` pass. */
const pass = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms));

beforeEach(() => {
  vi.useFakeTimers();
  engines.list.mockResolvedValue(empty);
  engines.refresh.mockResolvedValue(outcome(offered));
  engines.progress.mockResolvedValue(null);
  engines.cancel.mockResolvedValue(undefined);
  Object.assign(window, { launcher: { engines } });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.resetAllMocks();
});

const install = () => {
  fireEvent.click(screen.getByTestId("game-client-install"));
  fireEvent.submit(screen.getByRole("dialog").querySelector("form")!);
};

describe("GameClientSetting", () => {
  it("looks up what may be installed, and installs it with its progress", async () => {
    let done: (answer: EnginesOutcome) => void = () => undefined;
    engines.install.mockReturnValue(new Promise<EnginesOutcome>((resolve) => (done = resolve)));
    render(<GameClientSetting />);
    await pass();
    engines.progress.mockResolvedValue(download);
    install();
    expect(engines.install).toHaveBeenCalledWith({ backend: "emissary", version: "1.1.0", replace: false });
    await pass(500);
    expect(screen.getByTestId("game-client-progress").textContent).toContain("10 of 85 MB");
    fireEvent.click(screen.getByTestId("game-client-cancel"));
    expect(engines.cancel).toHaveBeenCalled();
    // Stopped by the player: no error.
    done(outcome(offered, { ok: false }));
    await pass();
    expect(screen.queryByTestId("game-client-progress")).toBeNull();
    expect(screen.queryByTestId("game-client-error")).toBeNull();
  });

  it("shows why a download failed", async () => {
    engines.install.mockResolvedValue(outcome(offered, { ok: false, message: "The connection was lost. Try again." }));
    render(<GameClientSetting />);
    await pass();
    install();
    await pass();
    expect(screen.getByTestId("game-client-error").textContent).toContain("The connection was lost.");
  });

  it("shows a download that went on while the page was left, to its end", async () => {
    engines.progress.mockResolvedValue(download);
    render(<GameClientSetting />);
    await pass();
    expect(screen.getByTestId("game-client-progress")).not.toBeNull();
    engines.progress.mockResolvedValue(null);
    const lists = engines.list.mock.calls.length;
    await pass(500);
    expect(screen.queryByTestId("game-client-progress")).toBeNull();
    expect(engines.list.mock.calls.length).toBe(lists + 1);
  });

  it("says when the versions could not be looked up", async () => {
    engines.refresh.mockResolvedValue(outcome(empty, { ok: false, message: "GitHub can't be reached." }));
    render(<GameClientSetting />);
    await pass();
    expect(screen.getByTestId("game-client-lookup-error").textContent).toContain("GitHub can't be reached.");
  });

  it("asks nothing of the network where the client is built in", async () => {
    engines.list.mockResolvedValue({ ...empty, linked: true });
    render(<GameClientSetting />);
    await pass();
    expect(engines.refresh).not.toHaveBeenCalled();
  });
});
