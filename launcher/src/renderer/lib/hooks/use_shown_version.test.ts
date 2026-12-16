import { describe, expect, it } from "vitest";

import { phoneVersionLabel } from "./use_shown_version";

describe("the phone's version under the logo", () => {
  it("shows the phone's release number", () => {
    expect(phoneVersionLabel("0.2.49-1", "0.2.49")).toBe("v0.2.49-1");
    expect(phoneVersionLabel("0.2.50-2", "0.2.50")).toBe("v0.2.50-2");
    expect(phoneVersionLabel("0.2.49", "0.2.49")).toBe("v0.2.49");
  });
  it("marks a test build", () => {
    expect(phoneVersionLabel("0.2.49-test-suggestions", "0.2.49")).toBe("v0.2.49 test");
  });
  it("falls back to the launcher's", () => {
    expect(phoneVersionLabel(undefined, "0.2.49")).toBe("v0.2.49");
    expect(phoneVersionLabel("weird", "0.2.49")).toBe("v0.2.49");
  });
});
