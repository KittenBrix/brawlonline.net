import { describe, expect, it } from "vitest";

import { fileNameOf } from "./support_box_messages";

describe("fileNameOf", () => {
  it("is the name, not the folder the file was in", () => {
    expect(fileNameOf("/data/user/0/net.brawlonline.tauri/cache/saving/logs.zip")).toBe("logs.zip");
    expect(fileNameOf("C:\\Users\\a\\logs.zip")).toBe("logs.zip");
    expect(fileNameOf("logs.zip")).toBe("logs.zip");
  });
});
