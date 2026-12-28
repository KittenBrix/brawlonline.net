// @vitest-environment jsdom
import { describe, expect, it } from "vitest";

import { backTarget, FRONT_MENU, handleBack, topModal } from "./back";

describe("backTarget", () => {
  it("is null at the front menu", () => {
    expect(backTarget("/main/play")).toBeNull();
    expect(backTarget("/main/play/")).toBeNull();
    expect(backTarget("/landing")).toBeNull();
  });
  it("goes from another page to the front menu", () => {
    expect(backTarget("/main/replays")).toBe(FRONT_MENU);
    expect(backTarget("/main/skins")).toBe(FRONT_MENU);
    expect(backTarget("/")).toBe(FRONT_MENU);
  });
  it("goes one level up inside a page", () => {
    expect(backTarget("/main/replays/a/b")).toBe("/main/replays/a");
    expect(backTarget("/main/replays/a")).toBe("/main/replays");
    expect(backTarget("/main/play/x")).toBe("/main/play");
  });
  it("closes Settings and any settings sub-address to the page it covered", () => {
    expect(backTarget("/settings", "/main/replays")).toBe("/main/replays");
    expect(backTarget("/settings/addons/x", "/main/skins")).toBe("/main/skins");
    expect(backTarget("/settings")).toBe(FRONT_MENU);
  });
});

describe("handleBack", () => {
  it("closes the top modal with Escape, before navigating", () => {
    window.location.hash = "#/settings";
    const modal = document.createElement("div");
    modal.className = "MuiModal-root";
    let escaped = false;
    modal.addEventListener("keydown", (e) => (escaped = (e as KeyboardEvent).key === "Escape"));
    document.body.append(modal);
    expect(topModal(document)).toBe(modal);
    expect(handleBack()).toBe(true);
    expect(escaped).toBe(true);
    expect(window.location.hash).toBe("#/settings");
    modal.remove();
  });
  it("navigates up, and says no at the front menu", () => {
    window.location.hash = "#/main/replays";
    expect(handleBack()).toBe(true);
    expect(window.location.hash).toBe("#/main/play");
    expect(handleBack()).toBe(false);
  });
});
