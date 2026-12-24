// Back never goes to a step that shows the same page: that click would change nothing.
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.stubGlobal("document", { querySelector: () => null });
const { back, closeRoute, currentRoute, fillRoute, go, isHere, recentPages, replaceRoute } = await import("./store");

describe("the history of pages", () => {
  beforeEach(() => { while (back()); replaceRoute({ view: "home" }); });
  const before = () => recentPages(-1).map((p) => p.route);

  it("makes no step of a page clicked while it's open, once the page filled its tab in", () => {
    go("library"); fillRoute({ tab: "all" });
    go("library"); fillRoute({ tab: "all" });
    expect(before()).toEqual([{ view: "home" }]);
    back();
    expect(currentRoute()).toEqual({ view: "home" });
  });

  it("keeps the step when the page it fills in is another", () => {
    go("library"); fillRoute({ tab: "roster" });
    go({ view: "library", kind: "ui" }); fillRoute({ tab: "all" });
    expect(before()).toEqual([{ view: "library", tab: "roster" }, { view: "home" }]);
  });

  it("opens a mod of Browse again with Back after it was closed, but only the last one", () => {
    const list = { view: "browse", character: "Ellen Joe" } as const;
    go(list);
    for (const modId of [1, 2, 3]) { go({ ...list, modId }); closeRoute(["modId"]); expect(currentRoute()).toEqual(list); }
    expect(before()).toEqual([{ ...list, modId: 3 }, list, { view: "home" }]);
    back();
    expect(currentRoute()).toEqual({ ...list, modId: 3 });
    closeRoute(["modId"]);
    expect(before()).toEqual([{ ...list, modId: 3 }, list, { view: "home" }]);
  });

  it("goes back to the character, never to one of your own mods that was open there", () => {
    const ellen = { view: "library", character: "Ellen Joe" } as const;
    go(ellen);
    for (const modId of ["a", "b"]) { go({ ...ellen, modId }); closeRoute(["modId"]); expect(currentRoute()).toEqual(ellen); }
    expect(before()).toEqual([{ view: "home" }]);
    go("downloads");
    back();
    expect(currentRoute()).toEqual(ellen);
    // the same with the mod still open, and after going from one mod to another
    for (const modId of ["a", "b"]) go({ ...ellen, modId });
    go("settings");
    expect(before()).toEqual([ellen, { view: "home" }]);
    // the character clicked while the mod is open: the same page, no step
    back(); go({ ...ellen, modId: "a" }); go(ellen);
    expect(before()).toEqual([{ view: "home" }]);
    go("settings");
    // opened from another page: the page it was on is the step
    go({ ...ellen, modId: "c" }); go("downloads");
    expect(before()).toEqual([ellen, { view: "settings" }, ellen, { view: "home" }]);
  });

  it("closes one of your own mods with Back while it's open", () => {
    const ellen = { view: "library", character: "Ellen Joe" } as const;
    go(ellen); go({ ...ellen, modId: "a" });
    back();
    expect(currentRoute()).toEqual(ellen);
    back();
    expect(currentRoute()).toEqual({ view: "home" });
  });

  it("opens a mod again that was opened from another page, and never one that's gone", () => {
    go({ view: "browse", modId: 7 });
    closeRoute(["modId"]);
    expect(currentRoute()).toEqual({ view: "browse" });
    back();
    expect(currentRoute()).toEqual({ view: "browse", modId: 7 });
    go({ view: "library", modId: "x" });
    closeRoute(["modId"], true);
    expect(before().some((r) => r.modId === "x")).toBe(false);
  });

  it("knows a link to the page that's open", () => {
    go({ view: "library", kind: "ui" }); fillRoute({ tab: "all" });
    expect(isHere({ tab: "all", kind: "ui", view: "library", character: undefined })).toBe(true);
    expect(isHere({ view: "library", tab: "all" })).toBe(false);
  });
});
