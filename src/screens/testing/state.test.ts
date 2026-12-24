import { describe, expect, it } from "vitest";
import { asSaved, mergeResults, type Saved } from "./state";

const page = (results: Saved["results"], cleared?: number): Saved => ({ v: 1, results, ...(cleared ? { cleared } : {}) });

describe("the checklist's results, shared with the sandbox copies", () => {
  it("keep what a sandbox copy marked while this page was open, each check as it was marked last", () => {
    const file = page({ a: { r: "pass", at: 20 }, b: { r: "fail", note: "seen in the copy", at: 30 } });
    const open = page({ a: { r: "fail", at: 25 }, c: { r: "skip", at: 40 } });
    expect(mergeResults(file, open)).toEqual(page({ a: { r: "fail", at: 25 }, b: { r: "fail", note: "seen in the copy", at: 30 }, c: { r: "skip", at: 40 } }));
    expect(mergeResults(open, file)).toEqual(mergeResults(file, open));
  });

  it("stay cleared, whatever a page left open still has", () => {
    const cleared = page({}, 50), old = page({ a: { r: "pass", at: 20 }, b: { r: "pass", at: 60 } });
    expect(mergeResults(old, cleared)).toEqual(page({ b: { r: "pass", at: 60 } }, 50));
    expect(mergeResults(cleared, old)).toEqual(page({ b: { r: "pass", at: 60 } }, 50));
  });

  it("read anything that isn't results as none yet", () => {
    expect(asSaved(null)).toEqual(page({}));
    expect(asSaved({ v: 1, results: { a: { r: "pass", at: 1 } }, cleared: 5 })).toEqual(page({ a: { r: "pass", at: 1 } }, 5));
  });
});
