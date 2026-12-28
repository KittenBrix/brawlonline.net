// @vitest-environment jsdom
// The path of a file the Tauri Android app's own dialog picked (src/android/phone/tauri/pick_for_input.ts).
import { expect, it, vi } from "vitest";

import { getPathForFile } from "./files";

vi.mock("./host", () => ({
  start: { platform: "linux", cwd: "/", driveCwds: {} },
  hostCall: vi.fn(),
  sendSync: vi.fn(),
  sendWithObjects: () => false,
}));

it("is the one it came with; a file of the page's own has none", () => {
  const picked = Object.assign(new File([], "a.zip"), { androidPath: "/f/Imported/a.zip" });
  expect(getPathForFile(picked)).toBe("/f/Imported/a.zip");
  expect(getPathForFile(new File([], "a.zip"))).toBe("");
});
