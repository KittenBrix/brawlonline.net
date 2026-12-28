// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { EngineClient, EngineOffer, EnginesState, EngineVersion } from "engines/ipc";
import type React from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { compareVersions } from "./compare_versions";
import { GameClientView } from "./game_client_view";

afterEach(cleanup);

const client = (id: string, name: string, extra: Partial<EngineClient> = {}): EngineClient => ({
  id,
  name,
  usable: true,
  reason: null,
  installed: 1,
  selected: false,
  ...extra,
});

const version = (v: string, extra: Partial<EngineVersion> = {}): EngineVersion => ({
  backend: "emissary",
  version: v,
  core: "0.2.77",
  selected: false,
  pinned: false,
  preview: false,
  offlineOnly: false,
  noOnline: false,
  usable: true,
  reason: null,
  sideloaded: false,
  ...extra,
});

const offer = (v: string, extra: Partial<EngineOffer> = {}): EngineOffer => ({
  backend: "emissary",
  version: v,
  core: "0.2.77",
  preview: false,
  offlineOnly: false,
  bytes: 85_405_652,
  ...extra,
});

const android: EnginesState = {
  clients: [
    client("emissary", "Emissary", { selected: true, installed: 2 }),
    client("dragoon", "Dragoon", {
      usable: false,
      reason: "Dragoon doesn't run on this device's processor (arm64).",
      installed: 0,
    }),
  ],
  versions: [version("1.1.0", { selected: true }), version("1.0.0", { offlineOnly: true })],
  offers: [offer("1.2.0-beta.1", { preview: true })],
  linked: false,
  gameRunning: false,
  ready: true,
};

type Props = Omit<React.ComponentProps<typeof GameClientView>, "state" | "actions">;

const view = (state: EnginesState = android, props: Props = {}) => {
  const actions = {
    selectClient: vi.fn(),
    select: vi.fn(),
    revert: vi.fn(),
    preview: vi.fn(),
    leavePreview: vi.fn(),
    pin: vi.fn(),
    unpin: vi.fn(),
    install: vi.fn(),
    cancel: vi.fn(),
    sideload: vi.fn(),
  };
  render(<GameClientView state={state} actions={actions} {...props} />);
  return actions;
};

/** The question that is open, and agreeing to it. */
const question = () => screen.getByRole("dialog").textContent ?? "";
const agree = () => fireEvent.submit(screen.getByRole("dialog").querySelector("form")!);

describe("GameClientView", () => {
  it("greys a client that can't run here and says why", () => {
    view();
    expect((screen.getByTestId("game-client-dragoon") as HTMLButtonElement).disabled).toBe(true);
    expect(screen.getByTestId("game-client-dragoon-reason").textContent).toBe(
      "Dragoon: Dragoon doesn't run on this device's processor (arm64).",
    );
    expect((screen.getByTestId("game-client-emissary") as HTMLButtonElement).disabled).toBe(false);
  });

  it("marks the versions: in use, newest, preview, offline only", () => {
    view();
    expect(screen.getByTestId("game-client-version-emissary-1.1.0").textContent).toContain("In use · Newest");
    expect(screen.getByTestId("game-client-version-emissary-1.0.0").textContent).toContain("Offline only");
    const beta = screen.getByTestId("game-client-version-emissary-1.2.0-beta.1").textContent;
    expect(beta).toContain("Preview");
    expect(beta).toContain("Not downloaded");
    expect(beta).not.toContain("Newest");
  });

  it("says that a client has no online play, whatever its version", () => {
    view({ ...android, versions: [version("1.0.0", { selected: true, offlineOnly: true, noOnline: true })] });
    const text = screen.getByTestId("game-client-version-emissary-1.0.0").textContent;
    expect(text).toContain("No online play yet: plays offline");
    expect(text).not.toContain("Offline only");
    expect(text).not.toContain("ⓘ");
  });

  it("goes back to an older version, tries a preview and pins the one in use", () => {
    const actions = view();
    fireEvent.click(screen.getByTestId("game-client-revert"));
    expect(actions.revert).toHaveBeenCalledWith("emissary", "1.0.0");
    fireEvent.click(screen.getByTestId("game-client-preview"));
    // It is downloaded first.
    expect(actions.preview).not.toHaveBeenCalled();
    agree();
    expect(actions.preview).toHaveBeenCalledWith("emissary", "1.2.0-beta.1");
    fireEvent.click(screen.getByTestId("game-client-pin"));
    expect(actions.pin).toHaveBeenCalledWith("emissary", "1.1.0");
  });

  it("leaves a preview, and lets a kept version be updated", () => {
    const actions = view({
      ...android,
      versions: [
        version("1.2.0-beta.1", {
          selected: true,
          preview: true,
          pinned: true,
        }),
        version("1.1.0"),
      ],
      offers: [],
    });
    expect(screen.getByTestId("game-client-version-emissary-1.2.0-beta.1").textContent).toContain("Kept");
    fireEvent.click(screen.getByTestId("game-client-leave-preview"));
    expect(actions.leavePreview).toHaveBeenCalled();
    fireEvent.click(screen.getByTestId("game-client-unpin"));
    expect(actions.unpin).toHaveBeenCalledWith("emissary", "1.2.0-beta.1");
  });

  it("shows one version on iOS, with nothing to change", () => {
    const actions = view({
      ...android,
      clients: [client("emissary", "Emissary", { selected: true })],
      versions: [version("0.2.77", { selected: true })],
      offers: [],
      linked: true,
    });
    expect(screen.getByTestId("game-client-version-emissary-0.2.77").textContent).toContain("In use");
    expect(screen.getByTestId("game-client-one-version").textContent).toContain(
      "install an earlier version of the app",
    );
    expect(screen.queryByRole("button", { name: /Keep|Use|Go back|preview/i })).toBeNull();
    expect((screen.getByTestId("game-client-emissary") as HTMLButtonElement).disabled).toBe(true);
    expect(actions.selectClient).not.toHaveBeenCalled();
  });

  it("shows why a choice was refused", () => {
    view(android, {
      error: "Dragoon 1.0.0 is too old: this launcher needs 1.2.0 or newer.",
    });
    const note = screen.getByTestId("game-client-error");
    expect(note.textContent).toContain("too old");
  });

  it("changes nothing under a game or while a change runs", () => {
    view({ ...android, gameRunning: true });
    expect((screen.getByTestId("game-client-emissary") as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByTestId("game-client-revert") as HTMLButtonElement).disabled).toBe(true);
    cleanup();
    view(android, { busy: true });
    expect((screen.getByTestId("game-client-pin") as HTMLButtonElement).disabled).toBe(true);
  });

  it("picks another client that is installed", () => {
    const actions = view({
      ...android,
      clients: [client("emissary", "Emissary", { selected: true }), client("dolphin", "Dolphin")],
    });
    fireEvent.click(screen.getByTestId("game-client-dolphin"));
    expect(actions.selectClient).toHaveBeenCalledWith("dolphin");
  });
});

describe("GameClientView's downloads", () => {
  const fresh: EnginesState = {
    ...android,
    clients: [
      client("emissary", "Emissary", { installed: 0 }),
      client("dolphin", "Dolphin", { installed: 0 }),
      client("other", "Other", { installed: 0 }),
    ],
    versions: [],
    offers: [
      offer("1.1.0"),
      ...["1.0.0", "0.9.0", "0.8.0", "0.7.0"].map((v) => offer(v, { offlineOnly: true })),
      offer("5.0.0", { backend: "dolphin" }),
    ],
  };

  it("installs a client that nothing was installed of, after asking with the size", () => {
    const actions = view(fresh);
    const buttons = screen.getAllByTestId("game-client-install");
    fireEvent.click(buttons[0]);
    expect(actions.install).not.toHaveBeenCalled();
    expect(question()).toContain("Download Emissary 1.1.0?");
    expect(question()).toContain("85 MB");
    agree();
    expect(actions.install).toHaveBeenCalledWith("emissary", "1.1.0", false);
    // Another client's too, and one with nothing to download says so.
    fireEvent.click(buttons[buttons.length - 1]);
    agree();
    expect(actions.install).toHaveBeenLastCalledWith("dolphin", "5.0.0", false);
    expect(screen.getByTestId("game-client-other-nothing").textContent).toContain("nothing to download yet");
  });

  it("asks before an older version is downloaded, and says it can't play online", () => {
    const actions = view({ ...android, offers: [offer("0.9.0", { offlineOnly: true })] });
    fireEvent.click(screen.getAllByTestId("game-client-revert")[1]);
    expect(question()).toContain("Online matches need the newest version");
    agree();
    expect(actions.revert).toHaveBeenCalledWith("emissary", "0.9.0");
  });

  it("does nothing when the player doesn't agree", () => {
    const actions = view(fresh);
    fireEvent.click(screen.getAllByTestId("game-client-install")[0]);
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(actions.install).not.toHaveBeenCalled();
  });

  it("shows the older versions when asked", () => {
    view(fresh);
    expect(screen.queryByTestId("game-client-version-emissary-0.8.0")).toBeNull();
    fireEvent.click(screen.getByTestId("game-client-emissary-older"));
    expect(screen.getByTestId("game-client-version-emissary-0.8.0")).not.toBeNull();
    expect(screen.queryByTestId("game-client-emissary-older")).toBeNull();
  });

  it("shows the progress, which can be stopped until it is installed", () => {
    const download = { backend: "emissary", version: "1.1.0", done: 21_000_000, total: 85_405_652 };
    const actions = view(fresh, { busy: true, progress: { ...download, phase: "downloading" } });
    expect(screen.getByTestId("game-client-progress").textContent).toContain("Downloading Emissary 1.1.0: 21 of 85 MB");
    expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("25");
    expect((screen.getAllByTestId("game-client-install")[0] as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByTestId("game-client-cancel"));
    expect(actions.cancel).toHaveBeenCalled();
    cleanup();
    view(fresh, { busy: true, progress: { ...download, phase: "installing" } });
    expect(screen.getByTestId("game-client-progress").textContent).toContain("Installing Emissary 1.1.0");
    expect(screen.queryByTestId("game-client-cancel")).toBeNull();
  });

  it("marks a client the player added, and replaces it only when they agree", () => {
    const actions = view({
      ...android,
      versions: [version("1.1.0", { selected: true, sideloaded: true })],
      offers: [offer("1.1.0")],
    });
    expect(screen.getByTestId("game-client-version-emissary-1.1.0").textContent).toContain("Added by you");
    fireEvent.click(screen.getByTestId("game-client-replace"));
    expect(question()).toContain("replaces the one you added yourself");
    agree();
    expect(actions.install).toHaveBeenCalledWith("emissary", "1.1.0", true);
  });

  it("updates to a newer build of an installed version", () => {
    const actions = view({
      ...android,
      versions: [version("1.1.0", { selected: true, offlineOnly: true })],
      offers: [offer("1.1.0")],
    });
    expect(screen.getByTestId("game-client-version-emissary-1.1.0").textContent).toContain("newer build");
    fireEvent.click(screen.getByTestId("game-client-replace"));
    agree();
    expect(actions.install).toHaveBeenCalledWith("emissary", "1.1.0", false);
  });

  it("adds a client from a file or a folder, with a warning first", () => {
    const actions = view();
    fireEvent.click(screen.getByTestId("game-client-add-file"));
    expect(question()).toContain("somebody you trust");
    agree();
    expect(actions.sideload).toHaveBeenCalledWith(false);
    fireEvent.click(screen.getByTestId("game-client-add-folder"));
    expect(question()).toContain("ppo-engine.json");
    agree();
    expect(actions.sideload).toHaveBeenLastCalledWith(true);
  });

  it("tells what a change has to tell, and that the versions could not be looked up", () => {
    view(android, { notice: "Fake 1.1.0 was added.", lookupError: "GitHub can't be reached." });
    expect(screen.getByTestId("game-client-notice").textContent).toBe("Fake 1.1.0 was added.");
    expect(screen.getByTestId("game-client-lookup-error").textContent).toContain("GitHub can't be reached.");
  });

  it("offers none of it where the client is built in", () => {
    view({
      ...fresh,
      clients: [client("emissary", "Emissary", { selected: true }), client("dolphin", "Dolphin", { installed: 0 })],
      versions: [version("0.2.77", { selected: true })],
      offers: [],
      linked: true,
    });
    expect(screen.queryByTestId("game-client-add")).toBeNull();
    expect(screen.queryByTestId("game-client-dolphin-nothing")).toBeNull();
  });
});

describe("compareVersions", () => {
  it("orders as semver does", () => {
    expect(compareVersions("1.10.0", "1.9.0")).toBe(1);
    expect(compareVersions("1.2.0-beta.1", "1.2.0")).toBe(-1);
    expect(compareVersions("1.2.0", "v1.2.0")).toBe(0);
    expect(compareVersions("1.2.0-beta.1", "1.2.0-beta.2")).toBe(-1);
  });
});
