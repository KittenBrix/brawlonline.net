// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";

vi.mock("./electron_shim", () => ({ ipcRenderer: { on: vi.fn() } }));

function set(target: object, values: Record<string, number>) {
  for (const [key, value] of Object.entries(values)) {
    Object.defineProperty(target, key, { value, configurable: true });
  }
}

/** The page's width for a screen of this size held this way, at this Interface zoom. */
async function pageWidth(width: number, height: number, zoom: number): Promise<number> {
  set(window.screen, { width, height });
  set(window, { innerWidth: width, innerHeight: height });
  const { setupViewport } = await import("./viewport");
  setupViewport(zoom);
  const content = document.querySelector<HTMLMetaElement>('meta[name="viewport"]')?.content;
  return Number(/width=(\d+)/.exec(content ?? "")?.[1]);
}

beforeEach(() => {
  vi.resetModules();
});

afterEach(() => {
  document.head.innerHTML = "";
});

it("a 16:9 or squarer screen held sideways is never as narrow as a phone held upright (usePhoneLayout, 759)", async () => {
  expect(await pageWidth(960, 540, 200)).toBe(780);
  vi.resetModules();
  expect(await pageWidth(1024, 768, 200)).toBe(780);
});

it("a wider page keeps the width of the screen's aspect", async () => {
  expect(await pageWidth(960, 540, 150)).toBe(853);
  vi.resetModules();
  expect(await pageWidth(800, 360, 200)).toBe(800);
});

it("held upright the page is as narrow as before", async () => {
  expect(await pageWidth(540, 960, 200)).toBe(490);
});
