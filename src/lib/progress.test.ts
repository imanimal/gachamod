import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { STEP_MS, callEnded, callStarted, noteProgress, progressOf, stepsOf } from "./progress";

beforeEach(() => { vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] }); vi.advanceTimersByTime(1000); });
afterEach(() => { vi.useRealTimers(); });

describe("a running command's progress", () => {
  it("shows its first step at once, then moves ten times a second at most", () => {
    callStarted("scan");
    const seen = new Set<number | null>();
    for (let i = 1; i <= 300; i++) { noteProgress("scan", i / 300); seen.add(progressOf("scan")); vi.advanceTimersByTime(1); }
    expect(progressOf("scan")).not.toBeNull();
    expect(seen.has(1 / 300)).toBe(true);
    expect(seen.size).toBeLessThanOrEqual(300 / STEP_MS + 1);
    // the last step isn't lost
    vi.advanceTimersByTime(STEP_MS);
    expect(progressOf("scan")).toBe(1);
    callEnded("scan");
    expect(progressOf("scan")).toBeNull();
  });

  it("keeps nothing from a step that comes after the call ended", () => {
    callStarted("scan");
    noteProgress("scan", 0.2);
    noteProgress("scan", 0.6);
    callEnded("scan");
    vi.advanceTimersByTime(STEP_MS * 2);
    noteProgress("scan", 0.9);
    expect(progressOf("scan")).toBeNull();
  });

  it("drops the numbers when the part it's at counts nothing, also at the same place on the bar", () => {
    callStarted("import");
    noteProgress("import", 0.5, 12, 24);
    expect(stepsOf("import")).toEqual({ done: 12, total: 24 });
    noteProgress("import", 0.5, null, null);
    expect(stepsOf("import")).toBeNull();
    expect(progressOf("import")).toBe(0.5);
    callEnded("import");
  });
});
