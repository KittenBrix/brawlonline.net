// @vitest-environment jsdom
// tauri_skins.test.tsx - the Skins page's parts in the Tauri Android app (README.md in the folder above).
import { cleanup, fireEvent, render } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const { showOpenDialog, preview, stopPreview } = vi.hoisted(() => ({
  showOpenDialog: vi.fn(),
  preview: vi.fn(async () => ({ ok: true, url: "/live/1" })),
  stopPreview: vi.fn(async () => undefined),
}));

const app = (bootstrap: object) => {
  vi.resetModules();
  Object.assign(window, { launcher: { bootstrap, common: { showOpenDialog }, skins: { preview, stopPreview } } });
};
const ANDROID = { isAndroid: true, isTauriMobile: true };
const IOS = { ...ANDROID, isIos: true };

beforeEach(() => app(ANDROID));
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  document.body.innerHTML = "";
});

/** Clicks a file input with the page's listener on; what its change event had, once there is one. */
async function click(html: string) {
  const { pickForInput } = await import("./pick_for_input");
  document.body.innerHTML = html;
  const input = document.body.firstElementChild as HTMLInputElement;
  const changed = vi.fn(() => Array.from(input.files ?? [], (f) => [f.name, (f as any).androidPath]));
  document.body.addEventListener("change", changed, { once: true });
  document.addEventListener("click", pickForInput, true);
  const native = input.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
  document.removeEventListener("click", pickForInput, true);
  return { changed, native };
}

it("a file input gets the files of the app's dialog, with their paths", async () => {
  showOpenDialog.mockResolvedValueOnce({ canceled: false, filePaths: ["/f/Imported/a.zip", "/f/Imported/b.pac"] });
  const { changed, native } = await click('<input type="file" multiple hidden accept=".zip,.pac">');
  expect(native).toBe(false);
  await vi.waitFor(() =>
    expect(changed).toHaveReturnedWith([
      ["a.zip", "/f/Imported/a.zip"],
      ["b.pac", "/f/Imported/b.pac"],
    ]),
  );
  expect(showOpenDialog).toHaveBeenCalledWith({
    properties: ["openFile", "multiSelections"],
    filters: [{ name: "", extensions: ["zip", "pac"] }],
  });
});

it("a cancelled dialog changes nothing, and other clicks are the page's", async () => {
  showOpenDialog.mockResolvedValueOnce({ canceled: true, filePaths: [] });
  const { changed } = await click('<input type="file">');
  await new Promise((resolve) => setTimeout(resolve, 5));
  expect(changed).not.toHaveBeenCalled();
  expect((await click('<input type="checkbox">')).native).toBe(true);
  expect(showOpenDialog).toHaveBeenCalledTimes(1);
});

const viewerProps = { stills: [], placeholder: null, pick: { kind: 0, slot: 1 }, onStill: () => undefined };

it("shows no live preview, which only a Dolphin can make", async () => {
  const { Viewer } = await import("./skins_parts");
  const page = render(<Viewer {...viewerProps} onPreview={() => undefined} />);
  expect(preview).not.toHaveBeenCalled();
  expect(page.queryByRole("button")).toBeNull();
});

it("Auto generate can be tapped: the pictures are drawn without a game", async () => {
  const { TAURI_SWAPS } = await import("../../../../.erb/configs/phone_layout");
  const swapped = (file: string) => TAURI_SWAPS.some((s) => s.file.test(`/renderer/pages/skins/${file}`));
  expect(["generate_art.tsx", "picture_menu.tsx", "use_auto_art.ts", "viewer.tsx"].map(swapped)).toEqual([
    false,
    false,
    false,
    true,
  ]);
  const { PictureMenu } = await import("@/pages/skins/picture_menu");
  const onMake = vi.fn();
  const edit = { making: [], cancellable: [], onCancel: vi.fn(), onUpload: vi.fn(), onReset: vi.fn(), onMake };
  const props = { kind: "portrait", picture: {}, edit } as unknown as ComponentProps<typeof PictureMenu>;
  const page = render(<PictureMenu {...props} />);
  fireEvent.click(page.getByRole("button"));
  fireEvent.click(page.getAllByRole("menuitem")[1]);
  expect(onMake).toHaveBeenCalledWith(["portrait"]);
});

it("iOS, which has the same bundle, keeps upstream's", async () => {
  app(IOS);
  const { Viewer } = await import("./skins_parts");
  render(<Viewer {...viewerProps} />);
  expect(preview).toHaveBeenCalledTimes(1);
});
