import { describe, expect, it } from "vitest";
import { STEADY_MS, pressCounts, sinceWhen, type Since } from "./steady";

describe("a button that becomes another one under the pointer", () => {
  const none: Since = { action: null, at: -Infinity };
  it("takes a press at once when it just appeared", () => {
    expect(pressCounts(sinceWhen(none, "Install", 1000), 1010)).toBe(true);
  });
  it("lets the second half of a double click do nothing, at each change", () => {
    const install = sinceWhen(none, "Install", 0), queued = sinceWhen(install, "Show in Downloads", 5000);
    expect(pressCounts(queued, 5200)).toBe(false);
    // the same action drawn again doesn't start the wait over
    expect(pressCounts(sinceWhen(queued, "Show in Downloads", 6400), 5000 + STEADY_MS)).toBe(true);
    expect(pressCounts(sinceWhen(queued, "Show in Mods", 9000), 9300)).toBe(false);
  });
});
