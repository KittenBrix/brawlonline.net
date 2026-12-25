// @vitest-environment jsdom
// skins_viewer.test.tsx - the live preview runs only while the page is on screen (README.md beside this file).
import { act, cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { Viewer } from "./skins_parts";

vi.mock("../electron_shim", () => ({ callApp: vi.fn() }));

const preview = vi.fn(async () => ({
  ok: true,
  url: "/live/4242/skins-live-1",
}));
const stopPreview = vi.fn(async () => undefined);
Object.assign(window, { launcher: { skins: { preview, stopPreview } } });

afterEach(cleanup);

function screen(shown: boolean) {
  Object.defineProperty(document, "hidden", {
    value: !shown,
    configurable: true,
  });
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"));
  });
}

it("closes behind a game or another app, and is started again back on screen", async () => {
  const pick = { kind: 0, slot: 1 };
  const page = render(<Viewer stills={[]} placeholder={null} pick={pick} onStill={() => undefined} />);
  const picture = () => page.container.querySelector("img")?.getAttribute("src");
  await waitFor(() => expect(picture()).toBe("/live/4242/skins-live-1"));
  expect(preview).toHaveBeenCalledTimes(1);

  screen(false);
  expect(stopPreview).toHaveBeenCalledTimes(1);
  expect(picture()).toBeUndefined();

  screen(true);
  await waitFor(() => expect(picture()).toBe("/live/4242/skins-live-1"));
  expect(preview).toHaveBeenCalledTimes(2);
});

it("starts from the skin's Preview button", () => {
  const onPreview = vi.fn();
  const page = render(
    <Viewer stills={[]} placeholder={null} pick={null} onPreview={onPreview} onStill={() => undefined} />,
  );
  fireEvent.click(page.getByRole("button"));
  expect(onPreview).toHaveBeenCalledTimes(1);
});
