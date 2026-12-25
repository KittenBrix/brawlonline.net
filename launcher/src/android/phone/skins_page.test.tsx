// @vitest-environment jsdom
// skins_page.test.tsx - a file input of the Skins page asks the app's picker (README.md beside this file).
import { afterEach, expect, it, vi } from "vitest";

import { pickForInput } from "./skins_page";
import { pickFiles } from "./skins_parts";

vi.mock("./skins_parts", () => ({ pickFiles: vi.fn() }));
vi.mock("@/pages/skins/skins_page", () => ({ SkinsPage: () => null }));
vi.mock("@/pages/music/player", () => ({ stopPlayer: vi.fn() }));

afterEach(() => {
  document.removeEventListener("click", pickForInput, true);
  document.body.innerHTML = "";
});

function click(html: string) {
  document.addEventListener("click", pickForInput, true);
  document.body.innerHTML = html;
  const element = document.body.firstElementChild as HTMLInputElement;
  const changed = vi.fn(() => Array.from(element.files ?? [], (f) => f.name));
  document.body.addEventListener("change", changed, { once: true });
  const native = element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
  return { changed, native };
}

it("the app's files are the input's, each time it is asked", async () => {
  for (const name of ["a.wav", "b.wav"]) {
    vi.mocked(pickFiles).mockResolvedValueOnce([new File([], name)]);
    const { changed, native } = click('<input type="file" hidden>');
    expect(native).toBe(false);
    await vi.waitFor(() => expect(changed).toHaveReturnedWith([name]));
  }
});

it("nothing picked changes nothing, and other clicks are the page's", async () => {
  vi.mocked(pickFiles).mockClear().mockResolvedValueOnce([]);
  const { changed } = click('<input type="file">');
  await new Promise((resolve) => setTimeout(resolve, 5));
  expect(changed).not.toHaveBeenCalled();
  expect(click('<input type="checkbox">').native).toBe(true);
  expect(pickFiles).toHaveBeenCalledTimes(1);
});
