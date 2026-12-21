import { afterEach, describe, expect, it, vi } from "vitest";

import { IOS_RELEASES_URL, latestIosReleaseUrl } from "./ios_release";

vi.mock("electron-log", () => ({ default: { warn: vi.fn() } }));

const release = (tag: string, prerelease = false) => ({
  tag_name: tag,
  html_url: `https://github.com/KittenBrix/brawlonline.net/releases/tag/${tag}`,
  draft: false,
  prerelease,
});

const respond = (body: unknown, ok = true) =>
  vi.spyOn(globalThis, "fetch").mockResolvedValue({ ok, status: ok ? 200 : 403, json: async () => body } as Response);

describe("latestIosReleaseUrl", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("is the newest published iOS release, past Android's and prereleases", async () => {
    respond([
      release("android-v0.2.64-2"),
      release("ios-v0.2.64-8", true),
      release("ios-v0.2.64-7"),
      release("ios-v0.2.64-6"),
    ]);
    await expect(latestIosReleaseUrl()).resolves.toBe(
      "https://github.com/KittenBrix/brawlonline.net/releases/tag/ios-v0.2.64-7",
    );
  });

  it("falls back to the list of iOS releases when GitHub can't be asked", async () => {
    respond({ message: "rate limited" }, false);
    await expect(latestIosReleaseUrl()).resolves.toBe(IOS_RELEASES_URL);
    vi.spyOn(globalThis, "fetch").mockRejectedValue(new Error("offline"));
    await expect(latestIosReleaseUrl()).resolves.toBe(IOS_RELEASES_URL);
  });

  it("falls back when no iOS release is listed", async () => {
    respond([release("android-v0.2.64-2")]);
    await expect(latestIosReleaseUrl()).resolves.toBe(IOS_RELEASES_URL);
  });
});
