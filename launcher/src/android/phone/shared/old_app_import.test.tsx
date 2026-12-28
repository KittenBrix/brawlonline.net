// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { OldAppFolder, OldAppResult, OldAppState } from "engines/ipc";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { OldAppFirstRun, OldAppSetting } from "./old_app_import";

vi.mock("electron-log", () => ({ default: { error: vi.fn() } }));

const old: OldAppState = { installed: true, fresh: true, waiting: false };
/** What the old app shows today. */
const today: OldAppFolder = {
  ok: true,
  message: null,
  launcher: false,
  free: 42e9,
  parts: [
    { id: "replays", count: 12, bytes: 34e6 },
    { id: "textures", count: 1, bytes: 5e6 },
    { id: "disc", count: 3000, bytes: 7.8e9 },
  ],
};
const done: OldAppResult = {
  ok: true,
  message: null,
  restart: false,
  parts: [{ id: "replays", done: 10, kept: 2, failed: 0, message: null }],
};
const engines = { oldApp: vi.fn(), oldAppPick: vi.fn(), oldAppRun: vi.fn() };

/** Lets the answers come. */
const settle = () => act(async () => void (await new Promise((resolve) => setTimeout(resolve, 0))));
const submit = async () => {
  fireEvent.submit(screen.getByRole("dialog").querySelector("form")!);
  await settle();
};
const box = (name: RegExp) => screen.getByRole<HTMLInputElement>("checkbox", { name });
const text = () => screen.getByRole("dialog").textContent;

beforeEach(() => {
  localStorage.clear();
  engines.oldApp.mockResolvedValue(old);
  engines.oldAppPick.mockResolvedValue(today);
  engines.oldAppRun.mockResolvedValue(done);
  Object.assign(window, { launcher: { engines } });
});

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

const open = async () => {
  render(<OldAppSetting />);
  await settle();
  fireEvent.click(screen.getByTestId("old-app-start"));
};

describe("OldAppSetting", () => {
  it("is not there without the old app", async () => {
    engines.oldApp.mockResolvedValue({ ...old, installed: false });
    render(<OldAppSetting />);
    await settle();
    expect(screen.queryByTestId("old-app-setting")).toBeNull();
  });

  it("brings over what is ticked, which the disc is not by itself", async () => {
    await open();
    expect(text()).toContain("Use this folder");
    await submit();
    expect(box(/^Replays \(12 files, 34 MB\)/).checked).toBe(true);
    expect(box(/^The extracted disc/).checked).toBe(false);
    expect(screen.getByTestId("old-app-disc-warning").textContent).toContain("7.8 GB of the 42.0 GB");
    fireEvent.click(box(/^Texture packs/));
    await submit();
    expect(engines.oldAppRun).toHaveBeenCalledWith(["replays"]);
    expect(screen.getByTestId("old-app-result").textContent).toBe("Replays: 10 brought over, 2 already here");
    await submit();
    expect(screen.queryByTestId("old-app-result")).toBeNull();
  });

  it("says what the old app does not show, and takes another folder", async () => {
    await open();
    await submit();
    expect(screen.getByTestId("old-app-missing").textContent).toContain("settings, sign-in, skins, stages, music");
    engines.oldAppPick.mockResolvedValue({
      ...today,
      launcher: true,
      parts: [
        { id: "settings", count: 0, bytes: 0 },
        { id: "signIn", count: 1, bytes: 0 },
      ],
    });
    fireEvent.click(screen.getByText("Choose another folder"));
    await settle();
    expect(box(/^Sign-in \(1 account\)/).checked).toBe(true);
    expect(screen.getByTestId("old-app-missing").textContent).not.toContain("does not show them");
    engines.oldAppRun.mockResolvedValue({ ...done, restart: true });
    await submit();
    expect(engines.oldAppRun).toHaveBeenCalledWith(["settings", "signIn"]);
    expect(screen.getByTestId("old-app-restart")).toBeTruthy();
  });

  it("can't start with nothing ticked", async () => {
    await open();
    await submit();
    fireEvent.click(box(/^Replays/));
    fireEvent.click(box(/^Texture packs/));
    expect(screen.getByText<HTMLButtonElement>("Bring over").disabled).toBe(true);
  });

  it("says why a folder was refused, and nothing when the picker was closed", async () => {
    await open();
    engines.oldAppPick.mockResolvedValue({ ...today, ok: false, parts: [] });
    await submit();
    expect(screen.queryByTestId("old-app-error")).toBeNull();
    engines.oldAppPick.mockResolvedValue({
      ...today,
      ok: false,
      parts: [],
      message: "Nothing of the old app is there.",
    });
    await submit();
    expect(screen.getByTestId("old-app-error").textContent).toBe("Nothing of the old app is there.");
  });

  it("tells a copy that was stopped from one that failed", async () => {
    engines.oldAppRun.mockResolvedValue({ ...done, ok: false });
    await open();
    await submit();
    await submit();
    expect(text()).toContain("Stopped. What came over stays.");
    cleanup();
    engines.oldAppRun.mockResolvedValue({ ...done, ok: false, message: "This device is full." });
    await open();
    await submit();
    await submit();
    expect(text()).toContain("This device is full.");
    expect(text()).not.toContain("Stopped.");
  });
});

describe("OldAppFirstRun", () => {
  it("asks once in a new profile", async () => {
    render(<OldAppFirstRun />);
    await settle();
    fireEvent.click(screen.getByText("Not now"));
    expect(screen.queryByRole("dialog")).toBeNull();
    cleanup();
    render(<OldAppFirstRun />);
    await settle();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it.each([{ installed: false }, { fresh: false }, { waiting: true }])("does not ask with %o", async (other) => {
    engines.oldApp.mockResolvedValue({ ...old, ...other });
    render(<OldAppFirstRun />);
    await settle();
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
