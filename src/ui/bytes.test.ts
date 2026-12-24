import { describe, expect, it } from "vitest";
import { formatBytes } from "./kit";

describe("formatBytes", () => {
  it("takes the next unit from a thousand on", () => {
    const MB = 1024 * 1024;
    expect(["1022", "1000", "999", "820", "1.5", "2048"].map((n) => formatBytes(Number(n) * MB))).toEqual(["1.0 GB", "1.0 GB", "999 MB", "820 MB", "1.5 MB", "2.0 GB"]);
    expect(formatBytes(1010 * 1024)).toBe("1.0 MB");
    expect(formatBytes(512)).toBe("512 B");
  });
});
