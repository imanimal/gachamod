// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import { describe, expect, it } from "vitest";
import { closestPages, foldsFor, matchMenus, type MatchMenu, type MatchRow } from "./searchMatch";

const fs = nodeFs as unknown as { readFileSync(file: URL, encoding: "utf8"): string };

// Reads the lists from the source rather than importing settingsSearch.ts, which pulls in the app's store and API.
const src = fs.readFileSync(new URL("./settingsSearch.ts", import.meta.url), "utf8");
const block = (from: string, to: string) => src.slice(src.indexOf(from), src.indexOf(to, src.indexOf(from)));
const move = /export const MOVE_KEYWORDS = "([^"]*)"/.exec(src)?.[1] ?? "";

const pages = [...block("export const PAGES", "export const SECTIONS")
  .matchAll(/\{ id: "([^"]+)", label: shown\(t\("([^"]+)"\)\), icon: "[^"]+", group: t\("([^"]+)"\), tip: t\("[^"]*"\)(?:,\s*keywords: "([^"]*)")? \}/g)]
  .map((m) => ({ id: m[1]!, label: m[2]!, group: m[3]!, keywords: m[4] ?? "" }));
const panels = [...block("export const SECTIONS", "export const SETTINGS")
  .matchAll(/\{ id: "([^"]+)", page: "([^"]+)", label: shown\(t\("([^"]+)"\)\), icon: "[^"]+", keywords: (?:"([^"]*)"|`\$\{MOVE_KEYWORDS\}([^`]*)`)(, more: true)? \}/g)]
  .map((m) => ({ id: m[1]!, page: m[2]!, label: m[3]!, keywords: m[4] ?? `${move}${m[5]}`, more: !!m[6] }));
/** The group of pages that starts closed (settingsSearch.ts ADVANCED). */
const FOLD = /export const ADVANCED = t\("([^"]+)"\)/.exec(src)?.[1] ?? "";
const rows: MatchRow[] = [...block("export const SETTINGS", "export const PROBLEM_LISTS")
  .matchAll(/^\s*\["(set-[a-z0-9-]+)", "([^"]+)", shown\(t\("([^"]+)"\)\), "([^"]*)"/gm)]
  .map((m) => [m[1]!, m[2]!, m[3]!, m[4]!] as const);
const lists = [...block("export const PROBLEM_LISTS", "async function")
  .matchAll(/\{ id: "([^"]+)", label: shown\(t\("([^"]+)"\)\), icon: "[^"]+", tip: t\("[^"]*"\),\s*keywords: "([^"]*)"/g)]
  .map((m) => ({ id: m[1]!, page: "problems", label: m[2]!, keywords: m[3]! }));

const settings: MatchMenu = { id: "settings", where: "Settings", pages, panels, rows };
const problems: MatchMenu = { id: "problems", where: "Problems", pages: [{ id: "problems", label: "Problems" }], panels: lists };
const menus = [settings, problems];

const find = (q: string) => matchMenus(q, menus);
/** Every setting row lit for a search. */
const litRows = (q: string) => find(q).flatMap((h) => h.rows);
/** Every panel drawn for a search, as "menu:panel". */
const drawn = (q: string) => find(q).flatMap((h) => h.panels.map((p) => `${h.menu}:${p}`));

describe("settings search lists", () => {
  it("reads the lists", () => {
    expect(pages.length).toBeGreaterThanOrEqual(15);
    expect(panels.length).toBeGreaterThan(30);
    expect(rows.length).toBeGreaterThan(50);
    expect(lists.map((l) => l.id)).toEqual(["problems", "fixes", "conflicts", "key-clashes", "history", "fixers"]);
    expect(pages.map((p) => p.id)).toEqual(expect.arrayContaining(["mods", "ingame", "makers"]));
  });

  it("reads every panel and which ones sit under Advanced settings", () => {
    expect(panels.length).toBe((block("export const SECTIONS", "export const SETTINGS").match(/^\s*\{ id: /gm) ?? []).length);
    expect(panels.filter((p) => p.more).length).toBeGreaterThan(10);
  });

  it("puts every panel on a page that exists", () => {
    const ids = new Set(pages.map((p) => p.id));
    expect(panels.filter((p) => !ids.has(p.page)).map((p) => p.id)).toEqual([]);
  });
});

describe("settings search matching", () => {
  it("forgives a typo", () => {
    expect(litRows("lanuage")).toContain("set-lang");
    expect(litRows("langauge")).toContain("set-lang");
    expect(litRows("banenr")).toContain("set-browse-banner");
    expect(litRows("trahs days")).toContain("set-trash-days");
  });

  it("takes the words in any order", () => {
    expect(litRows("language change")).toContain("set-lang");
    expect(litRows("change language")).toContain("set-lang");
    expect(litRows("banner browse")).toContain("set-browse-banner");
  });

  it("doesn't draw every page for a short or loose search", () => {
    expect(find("language").map((h) => h.page)).toEqual(["general"]);
    expect(drawn("banner").length).toBeLessThanOrEqual(4);
    expect(drawn("share").length).toBeLessThanOrEqual(4);
    expect(drawn("tools").length).toBeLessThanOrEqual(8);
    expect(drawn("a").length).toBeLessThanOrEqual(12);
    expect(drawn("e").length).toBeLessThanOrEqual(12);
  });

  it("finds nothing for nonsense", () => {
    expect(find("qwzx")).toEqual([]);
    expect(find("qqqq")).toEqual([]);
    expect(find("   ")).toEqual([]);
  });

  it("finds the pages that came from Tools", () => {
    expect(find("mod makers")[0]?.page).toBe("makers");
    expect(drawn("shader cache")).toContain("settings:dev");
    expect(drawn("find a hash")).toContain("settings:hash");
    expect(drawn("key list")).toContain("settings:keylist");
    expect(drawn("switch skins in game")).toContain("settings:ingame");
    expect(drawn("gachamod file")).toContain("settings:packs");
    expect(drawn("share and import")).toContain("settings:packs");
    expect(drawn("import from imm")).toContain("settings:others");
    expect(find("tools").map((h) => h.page)).toEqual(expect.arrayContaining(["ingame", "makers"]));
  });

  it("finds the lists on Mods' Problems tab", () => {
    expect(drawn("conflicts")).toContain("problems:conflicts");
    expect(drawn("key clash")).toContain("problems:key-clashes");
    expect(drawn("broken mods")).toEqual(expect.arrayContaining(["problems:problems", "problems:fixes"]));
    expect(drawn("fixer")).toContain("problems:fixers");
    expect(drawn("undo a fix")).toContain("problems:history");
    expect(drawn("game update broke")).toContain("problems:fixes");
  });

  it("leaves out what `skip` names", () => {
    expect(matchMenus("language", menus, (id) => id === "set-lang").flatMap((h) => h.rows)).not.toContain("set-lang");
  });
});

describe("folded settings", () => {
  const folds = (id: string) => foldsFor(id, settings, FOLD);

  it("says what a route opens on the way", () => {
    expect(FOLD).toBe("Advanced");
    expect(folds("set-gpu")).toEqual({ page: "general", group: false, more: true });
    expect(folds("graphics")).toEqual({ page: "general", group: false, more: true });
    expect(folds("set-lang")).toEqual({ page: "general", group: false, more: false });
    expect(folds("general")).toEqual({ page: "general", group: false, more: false });
    expect(folds("hash")).toEqual({ page: "makers", group: true, more: false });
    expect(folds("set-admin")).toEqual({ page: "launch", group: true, more: false });
    expect(folds("set-tester")).toEqual({ page: "feedback", group: false, more: true });
    expect(folds("no-such-thing")).toBeUndefined();
  });

  it("lists the Advanced group last", () => {
    const at = pages.findIndex((p) => p.group === FOLD);
    expect(at).toBeGreaterThan(0);
    expect(pages.slice(at).every((p) => p.group === FOLD)).toBe(true);
    expect(pages.filter((p) => p.group === FOLD).map((p) => p.id)).toEqual(["launch", "makers"]);
  });

  it("keeps what most people change out of the folds", () => {
    const basic = ["set-lang", "set-scheme", "set-accent", "games", "mod-folders", "others", "set-mod-updates", "set-trash-days",
      "ingame", "set-hotkeys-menu", "set-gb-signin", "set-nsfw", "set-usage", "set-crashes", "set-app-updates", "set-app-check", "about"];
    expect(basic.filter((id) => { const f = folds(id); return !f || f.group || f.more; })).toEqual([]);
  });

  it("finds every folded panel by its name", () => {
    const folded = panels.filter((p) => p.more || pages.find((x) => x.id === p.page)?.group === FOLD);
    expect(folded.length).toBeGreaterThan(15);
    expect(folded.filter((p) => !drawn(p.label).includes(`settings:${p.id}`)).map((p) => p.id)).toEqual([]);
  });

  it("finds a single setting under Advanced settings", () => {
    expect(litRows("hardware acceleration")).toContain("set-gpu");
    expect(litRows("window cache limit")).toContain("set-window-cache");
    expect(litRows("tester options")).toContain("set-tester");
    expect(litRows("rendering log")).toContain("set-render-log");
  });

  it("finds the Sharing page", () => {
    for (const q of ["share", "sharing", "send mods to a friend", "export", "import", "pack"]) {
      expect([q, find(q).map((h) => h.page)]).toEqual([q, expect.arrayContaining(["sharing"])]);
    }
  });
});

describe("closest pages", () => {
  it("offers the pages that look most like a search that found nothing", () => {
    expect(closestPages("storaje", settings)).toContain("disk");
    expect(closestPages("downlods", settings)[0]).toBe("downloads");
  });

  it("offers none when nothing is close", () => {
    expect(closestPages("qwzx", settings)).toEqual([]);
    expect(closestPages("qqqq", settings)).toEqual([]);
    expect(closestPages("", settings)).toEqual([]);
  });

  it("offers at most two", () => {
    expect(closestPages("mods games", settings).length).toBeLessThanOrEqual(2);
  });
});
