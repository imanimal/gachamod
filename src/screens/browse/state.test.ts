// Which filters Browse opens with, by how it was reached (state.ts, "Which filters stay"), and that For you, once a sort,
// can't come back through a saved set.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
const { back, closeRoute, currentRoute, go, replaceRoute, consumeRoute, setGames } = await import("../../lib/store");
const { DEFAULTS, beginVisit, browseFor, endAsked, endVisit, enterStep, getFilters, neededHere, openBrowse, openForYou, setFilters, takeRouteFilters } = await import("./state");
const { readSaved } = await import("./saved");
// the store reads how far the page is scrolled as it leaves it
vi.stubGlobal("document", { querySelector: () => null });

const AT = { scroll: 0, limit: 36 };
type Where = Parameters<typeof beginVisit>[1];
/** Browse mounts, as GbBrowser does it. */
function open(where: Where = "browse") {
  const place = beginVisit("zzz", where);
  endAsked("zzz");
  if (where === "browse") consumeRoute(["search", "character"]);
  const step = enterStep("zzz", where!, null, AT).step;
  return { place, step, now: () => getFilters("zzz", where) };
}
const pick = (s: ReturnType<typeof open>, f: Parameters<typeof setFilters>[1], where: Where = "browse") => { setFilters("zzz", f, where); s.step.f = getFilters("zzz", where); };
const leave = (at = AT, empty = false, where: Where = "browse") => endVisit("zzz", where!, at, empty);

describe("the filters Browse opens with", () => {
  beforeEach(() => { vi.useFakeTimers(); while (back()); replaceRoute({ view: "home" }); });
  // a visit long ago, so the next test starts plain
  afterEach(() => { leave(AT, true); vi.useRealTimers(); });

  it("keeps them for a quick look elsewhere, with the place", () => {
    go("browse"); const a = open(); pick(a, { character: "Yuzuha" }); leave({ scroll: 900, limit: 72 });
    go("downloads"); go("browse");
    expect(open()).toMatchObject({ place: { scroll: 900, limit: 72 } });
    expect(getFilters("zzz").character).toBe("Yuzuha");
  });

  it("starts plain after half an hour, or when the last visit found nothing", () => {
    go("browse"); pick(open(), { character: "Yuzuha", hq: true }); leave();
    vi.advanceTimersByTime(31 * 60_000);
    go("home"); go("browse");
    expect(open().now()).toEqual(DEFAULTS);
    pick(open(), { character: "Eldreda Sunbringer" }); leave(AT, true);
    go("library"); go("browse");
    expect(open().now()).toEqual(DEFAULTS);
  });

  it("shows only what a link asks for", () => {
    go("browse"); pick(open(), { kind: "ui", hq: true, search: "neon", sort: "month" }); leave();
    go("library"); go({ view: "browse", character: "Seed" });
    expect(open().now()).toEqual({ ...DEFAULTS, character: "Seed" });
    leave();
    go({ view: "browse", search: " maid " });
    takeRouteFilters("zzz");
    expect(getFilters("zzz")).toEqual({ ...DEFAULTS, search: "maid", sort: "relevance" });
  });

  it("gives each step of the history its own, for Back", () => {
    go("browse"); const a = open(); pick(a, { kind: "ui" }); a.step.scroll = 500;
    openBrowse("zzz", { character: "Seed" });
    const b = enterStep("zzz", "browse", a.step, AT).step;
    expect(getFilters("zzz")).toEqual({ ...DEFAULTS, character: "Seed" });
    back();
    const again = enterStep("zzz", "browse", b, AT);
    expect(again.back).toBe(true);
    expect(again.step.scroll).toBe(500);
    expect(getFilters("zzz")).toEqual({ ...DEFAULTS, kind: "ui" });
  });

  it("keep for a character's name on a card, all but the search, and come back with Back", () => {
    setGames([{ id: "zzz", shown: true } as Parameters<typeof setGames>[0][number]]);
    go("browse"); const a = open(); pick(a, { ...DEFAULTS, sort: "likes", hideInstalled: true }); pick(a, { search: "maid" });
    expect(getFilters("zzz").sort).toBe("relevance");
    expect(browseFor("zzz", { character: "Seed" })).toBe(true);
    const b = enterStep("zzz", "browse", a.step, AT).step;
    expect(getFilters("zzz")).toEqual({ ...DEFAULTS, sort: "likes", hideInstalled: true, character: "Seed" });
    expect(browseFor("zzz", { character: "seed" }), "there already").toBe(false);
    back(); const again = enterStep("zzz", "browse", b, AT).step;
    expect(getFilters("zzz")).toMatchObject({ search: "maid", character: null, hideInstalled: true });
    browseFor("zzz", { character: "Seed" }); enterStep("zzz", "browse", again, AT);
    go({ view: "browse", modId: 7 });
    expect(browseFor("zzz", { character: "Seed" }), "closes the mod's page").toBe(true);
    expect(currentRoute()).toEqual({ view: "browse" });
    go({ view: "browse", user: 5 });
    expect(browseFor("zzz", { character: "Seed" })).toBe(true);
    expect(getFilters("zzz"), "from a creator's page only the character").toEqual({ ...DEFAULTS, character: "Seed" });
    endAsked("zzz");
  });

  it("leaves the page before a mod as it was when the filters change after closing it", () => {
    go("browse"); const list = open(); pick(list, { kind: "ui" });
    go({ view: "browse", modId: 7 });
    const mod = enterStep("zzz", "browse", list.step, AT).step;
    closeRoute(["modId"]);
    const closed = enterStep("zzz", "browse", mod, AT).step;
    setFilters("zzz", { character: "Seed" }); closed.f = getFilters("zzz");
    back(); enterStep("zzz", "browse", closed, AT);
    back(); enterStep("zzz", "browse", mod, AT);
    expect(getFilters("zzz")).toEqual({ ...DEFAULTS, kind: "ui" });
  });

  it("is left alone by For you", () => {
    go("browse"); pick(open(), { character: "Yuzuha" }); leave();
    openForYou();
    expect(getFilters("zzz").character).toBe("Yuzuha");
    go("browse");
    expect(open().now()).toMatchObject({ sort: "ripe", character: "Yuzuha" });
  });

  it("keeps Home's and a character's Online tab apart from Browse", () => {
    go("home"); const h = open("home"); pick(h, { search: "swim" }, "home");
    go("browse");
    expect(open().now()).toEqual(DEFAULTS);
    go({ view: "library", character: "Seed", tab: "online" });
    expect(open("char:Seed").now()).toEqual(DEFAULTS);
  });
});

describe("saved filters from an earlier version", () => {
  const set = (id: string, name: string, f: Record<string, unknown>) => ({ id, name, f: { ...DEFAULTS, ...f } });
  it("lose the For you sort and keep the rest", () => {
    expect(readSaved([
      set("a", "For you", { sort: "foryou" }),
      set("b", "Yuzuha, For you", { sort: "foryou", character: "Yuzuha" }),
      set("c", "my picks", { sort: "foryou", kind: "ui" }),
      set("d", "Yuzuha again", { sort: "foryou", character: "Yuzuha" }),
      set("e", "Most liked", { sort: "likes" }),
      { id: 4 }, null,
    ])).toEqual([
      set("b", "Yuzuha", { character: "Yuzuha" }),
      set("c", "my picks", { kind: "ui" }),
      set("e", "Most liked", { sort: "likes" }),
    ]);
  });
});

describe("a mod that another one needs", () => {
  const lib = { byMod: new Map([[7, [{ id: "a", name: "Coat" }]]]), archived: new Map(), chars: new Map(), names: ["coat", "bottomheavyyelanv2"] } as unknown as Parameters<typeof neededHere>[0];
  it("is here by its page, or by its name when it came without a link", () => {
    expect(neededHere(lib, { id: 7, name: "" })).toMatchObject({ mods: [{ id: "a" }], known: true });
    expect(neededHere(lib, { id: 8, name: "Bottom Heavy Yelan" })).toEqual({ mods: [], known: true });
    expect(neededHere(lib, { id: 8, name: "Hat" }).known).toBe(false);
    // a short name says too little
    expect(neededHere(lib, { id: 8, name: "Coat" }).known).toBe(false);
    expect(neededHere(lib, { id: 8, name: "" }).known).toBe(false);
  });
});
