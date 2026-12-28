// @vitest-environment jsdom
// use_emissary.test.tsx - Emissary's popup in the Tauri Android app downloads from the client store (use_emissary.ts).
import type { EmissaryState } from "@dolphin/emissary/types";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { EngineDownload, EnginesOutcome, EnginesState } from "engines/ipc";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

vi.mock("electron-log", () => ({ default: { warn: vi.fn(), error: vi.fn() } }));

const MISSING = {
  status: "notInstalled",
  installed: null,
  latest: null,
  latestError: null,
  upToDate: false,
  downloadBytes: 0,
  diskBytes: 7_300_000_000,
  staged: null,
  job: null,
  running: false,
  error: null,
} as unknown as EmissaryState;
const READY = {
  ...MISSING,
  status: "ready",
  upToDate: true,
  installed: { version: "v0.7.40", playsOnline: true },
} as unknown as EmissaryState;

const offer = (version: string, extra = {}) => ({
  backend: "emissary",
  version,
  core: "0.2.77",
  preview: false,
  offlineOnly: false,
  bytes: 81_000_000,
  ...extra,
});
const installed = (version: string, extra = {}) => ({
  backend: "emissary",
  version,
  core: "0.2.77",
  selected: true,
  pinned: false,
  preview: false,
  offlineOnly: false,
  usable: true,
  reason: null,
  sideloaded: false,
  noOnline: false,
  ...extra,
});
const store = (extra: Partial<EnginesState> = {}): EnginesState => ({
  clients: [],
  versions: [],
  offers: [],
  linked: false,
  gameRunning: false,
  ready: true,
  ...extra,
});
const answer = (state: EnginesState, extra: Partial<EnginesOutcome> = {}): EnginesOutcome => ({
  ok: true,
  message: null,
  state,
  ...extra,
});
const OFFERED = store({
  offers: [offer("0.7.39"), offer("0.8.0", { offlineOnly: true }), offer("0.7.40")],
});

const emissary = {
  getState: vi.fn(),
  install: vi.fn(),
  cancel: vi.fn(),
  onState: vi.fn(),
};
const engines = {
  list: vi.fn(),
  refresh: vi.fn(),
  progress: vi.fn(),
  install: vi.fn(),
  select: vi.fn(),
  cancel: vi.fn(),
};

const pass = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms));

beforeEach(() => {
  vi.useFakeTimers();
  vi.resetModules();
  Object.assign(window, {
    launcher: {
      bootstrap: { isAndroid: true, isTauriMobile: true },
      emissary,
      engines,
    },
  });
  emissary.getState.mockResolvedValue(MISSING);
  emissary.install.mockResolvedValue(READY);
  engines.list.mockResolvedValue(OFFERED);
  engines.refresh.mockResolvedValue(answer(OFFERED));
  engines.progress.mockResolvedValue(null);
  engines.cancel.mockResolvedValue(undefined);
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.resetAllMocks();
});

/** Upstream's popup over our module, as the phone's page has it. */
async function popup() {
  const ours = await import("./use_emissary");
  const { EmissaryDialogView } = await import("@/lib/emissary/emissary_dialog_view");
  const Popup = () => (
    <EmissaryDialogView
      open={true}
      state={ours.useEmissary((s) => s.state)}
      onClose={vi.fn()}
      onGet={() => void ours.installEmissary()}
      onCancel={ours.cancelEmissary}
      onPlay={vi.fn()}
      onOpenRepo={vi.fn()}
    />
  );
  render(<Popup />);
  act(() => ours.watchEmissary());
  await pass();
  return ours;
}

it("downloads the newest version that plays online, with its progress, and can play then", async () => {
  let done: (outcome: EnginesOutcome) => void = () => undefined;
  engines.install.mockReturnValue(new Promise<EnginesOutcome>((resolve) => (done = resolve)));
  await popup();
  // Its size, not the "0 KB, 7.3 GB on disk" of upstream's downloader.
  expect(screen.getByTestId("emissary-get").textContent).toMatch(/Download \(\d+ MB download, 2\d\d MB on disk\)/);
  const progress: EngineDownload = {
    backend: "emissary",
    version: "0.7.40",
    done: 40_500_000,
    total: 81_000_000,
    phase: "downloading",
  };
  engines.progress.mockResolvedValue(progress);
  fireEvent.click(screen.getByTestId("emissary-get"));
  await pass();
  expect(engines.install).toHaveBeenCalledWith({
    backend: "emissary",
    version: "0.7.40",
    replace: false,
  });
  expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("50");
  engines.progress.mockResolvedValue(null);
  emissary.getState.mockResolvedValue(READY);
  engines.list.mockResolvedValue(store({ versions: [installed("0.7.40")] }));
  done(answer(store({ versions: [installed("0.7.40")] })));
  await pass(500);
  expect(screen.getByTestId("emissary-play")).not.toBeNull();
  expect(screen.queryByRole("progressbar")).toBeNull();
  expect(emissary.install).not.toHaveBeenCalled();
});

it("says why a download failed, and nothing when the player stopped it", async () => {
  engines.install.mockResolvedValue(answer(OFFERED, { ok: false, message: "The connection was lost." }));
  await popup();
  fireEvent.click(screen.getByTestId("emissary-get"));
  await pass(500);
  expect(screen.getByText("The connection was lost.")).not.toBeNull();
  engines.install.mockResolvedValue(answer(OFFERED, { ok: false }));
  fireEvent.click(screen.getByTestId("emissary-get"));
  await pass(500);
  expect(screen.queryByText("The connection was lost.")).toBeNull();
});

it("stops the download", async () => {
  engines.install.mockReturnValue(new Promise(() => undefined));
  await popup();
  engines.progress.mockResolvedValue({
    backend: "emissary",
    version: "0.7.40",
    done: 1,
    total: 2,
    phase: "downloading",
  });
  fireEvent.click(screen.getByTestId("emissary-get"));
  await pass();
  fireEvent.click(screen.getByTestId("emissary-cancel"));
  expect(engines.cancel).toHaveBeenCalled();
  expect(emissary.cancel).not.toHaveBeenCalled();
});

it("says why GitHub could not be asked", async () => {
  engines.refresh.mockResolvedValue(answer(store(), { ok: false, message: "No internet connection." }));
  engines.list.mockResolvedValue(store());
  await popup();
  expect(screen.getByText("No internet connection.")).not.toBeNull();
  fireEvent.click(screen.getByTestId("emissary-get"));
  await pass(500);
  expect(screen.getByText("No internet connection.")).not.toBeNull();
  expect(engines.install).not.toHaveBeenCalled();
});

it("shows an update of the version in use, not of one the player keeps", async () => {
  emissary.getState.mockResolvedValue(READY);
  const newer = (extra = {}) =>
    store({
      versions: [installed("0.7.40", extra)],
      offers: [offer("0.7.41")],
    });
  engines.refresh.mockResolvedValue(answer(newer()));
  engines.list.mockResolvedValue(newer());
  engines.install.mockResolvedValue(answer(newer()));
  const { useEmissary, refreshEmissary, installEmissary } = await popup();
  expect(useEmissary.getState().state).toMatchObject({
    status: "updateAvailable",
    latest: { version: "v0.7.41" },
  });
  await act(() => installEmissary());
  expect(engines.install).toHaveBeenCalledWith({
    backend: "emissary",
    version: "0.7.41",
    replace: false,
  });
  engines.refresh.mockResolvedValue(answer(newer({ pinned: true })));
  await act(() => refreshEmissary(true));
  expect(useEmissary.getState().state).toBe(READY);
});

it("leaves the disc's files, and iOS, to upstream", async () => {
  emissary.getState.mockResolvedValue({ ...READY, status: "needsFiles" });
  const android = await popup();
  await act(() => android.installEmissary());
  expect(emissary.install).toHaveBeenCalledTimes(1);
  cleanup();
  vi.resetModules();
  engines.refresh.mockClear();
  window.launcher.bootstrap.isIos = true;
  emissary.getState.mockResolvedValue(MISSING);
  const ios = await popup();
  await act(() => ios.installEmissary());
  expect(emissary.install).toHaveBeenCalledTimes(2);
  expect(engines.refresh).not.toHaveBeenCalled();
});
