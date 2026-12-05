// Tests for the GameBanana helpers that don't need a DOM: links, list parsing, update checks.
import { afterEach, describe, expect, it, vi } from "vitest";
import { HQ_PASS, bestFile, borrowedRecord, buildRequest, characterList, isSourceFile, gbLinkTarget, hasNewerFile, hqScore, hqShape, imageToCover, kindOf, listByCreators, listMods, modPage, nameClose, onCharacters, parseGbLink, topMods } from "./gamebanana";
import type { ModEntry } from "./api";
import type { GbFile, GbMod } from "./gamebanana";

describe("nameClose", () => {
  it("matches a creator's name loosely", () => {
    expect(nameClose("avgv", "AVGV")).toBe(true);
    expect(nameClose("haezeker", "Haezeker_")).toBe(true);
    expect(nameClose("haeze", "Haezeker")).toBe(true);
    expect(nameClose("haezekr", "Haezeker")).toBe(true);
    expect(nameClose("haise", "Haise Sasaki")).toBe(true);
    expect(nameClose("sasaki", "Haise Sasaki")).toBe(true);
  });
  it("leaves other names alone", () => {
    expect(nameClose("burnice", "LeoMods_")).toBe(false);
    expect(nameClose("ab", "ab")).toBe(false);
    expect(nameClose("blue", "Bluetooth Bob")).toBe(true);
    expect(nameClose("haezeker", "Heehee Haha")).toBe(false);
  });
});

describe("parseGbLink", () => {
  it("reads every link shape", () => {
    expect(parseGbLink("https://gamebanana.com/mods/527935")).toEqual({ modId: 527935 });
    expect(parseGbLink("gamebanana.com/mods/527935/")).toEqual({ modId: 527935 });
    expect(parseGbLink("https://www.gamebanana.com/mods/527935?tab=files#x")).toEqual({ modId: 527935 });
    expect(parseGbLink("https://gamebanana.com/mods/download/527935")).toEqual({ modId: 527935 });
    expect(parseGbLink("https://gamebanana.com/mods/download/637020#FileInfo_1821114")).toEqual({ modId: 637020, fileId: 1821114 });
    expect(parseGbLink("https://gamebanana.com/mmdl/1857996,Mod,527935")).toEqual({ modId: 527935, fileId: 1857996 });
    expect(parseGbLink("gachamod:https://gamebanana.com/mmdl/1857996,Mod,527935")).toEqual({ modId: 527935, fileId: 1857996 });
    expect(parseGbLink("gachamod://mod/42/")).toEqual({ modId: 42 });
    expect(parseGbLink("  https://gamebanana.com/mods/7  ")).toEqual({ modId: 7 });
  });
  it("refuses what isn't a mod link", () => {
    expect(parseGbLink("https://gamebanana.com/dl/1857996")).toBeNull();
    expect(parseGbLink("https://gamebanana.com/mods/cats/30305")).toBeNull();
    expect(parseGbLink("https://example.com/mods/5")).toBeNull();
    expect(parseGbLink("")).toBeNull();
  });
});

const index = {
  _aMetadata: { _nRecordCount: 31, _bIsComplete: false, _nPerpage: 30 },
  _aRecords: [
    {
      _idRow: 739901, _sModelName: "Mod", _sName: "severian but black", _sProfileUrl: "https://gamebanana.com/mods/739901",
      _tsDateAdded: 1794558612, _tsDateModified: 1794558612,
      _aPreviewMedia: { _aImages: [{ _sType: "screenshot", _sBaseUrl: "https://images.gamebanana.com/img/ss/mods", _sFile: "a.jpg", _sFile530: "530-90_a.jpg", _wFile530: 530, _hFile530: 510 }] },
      _aSubmitter: { _idRow: 1, _sName: "waveee", _sAvatarUrl: "https://images.gamebanana.com/static/img/defaults/avatar.gif" },
      _aRootCategory: { _sName: "Character Skins", _sProfileUrl: "https://gamebanana.com/mods/cats/30305" },
      _aSubCategory: { _sName: "Severian Lowell", _sProfileUrl: "https://gamebanana.com/mods/cats/50548", _sIconUrl: "https://images.gamebanana.com/x.png" },
      _sInitialVisibility: "warn", _bHasContentRatings: true, _nLikeCount: 2, _nViewCount: 12,
    },
    { _idRow: "not a number" },
    { _idRow: 5, _sModelName: "Tool", _sName: "a tool" },
  ],
};
const chars = [{ _idRow: 50548, _sName: "Severian Lowell", _sIconUrl: "https://images.gamebanana.com/x.png" }];

function stubFetch(routes: Array<[RegExp, unknown]>) {
  const f = vi.fn(async (url: string) => {
    const hit = routes.find(([re]) => re.test(url));
    return { ok: !!hit, status: hit ? 200 : 404, json: async () => hit?.[1] } as Response;
  });
  vi.stubGlobal("fetch", f);
  return f;
}

afterEach(() => vi.unstubAllGlobals());

describe("listMods", () => {
  it("parses cards, skips unknown shapes and names the character", async () => {
    stubFetch([[/Mod\/Index/, index], [/Mod\/Categories\?_idCategoryRow=30305/, chars]]);
    const r = await listMods({ gbGameId: 19567, page: 1, perPage: 30, sort: "newest" });
    expect(r.items).toHaveLength(1);
    const c = r.items[0]!;
    expect(c.character).toBe("Severian Lowell");
    expect(c.category?.id).toBe(50548);
    expect(c.nsfw).toBe(true);
    expect(c.image?.s530).toBe("https://images.gamebanana.com/img/ss/mods/530-90_a.jpg");
    expect(r.complete).toBe(false);
    expect(r.total).toBe(31);
  });
});

const profile = {
  _idRow: 527935, _sName: "Censor Remover", _sProfileUrl: "https://gamebanana.com/mods/527935", _tsDateAdded: 100, _tsDateUpdated: 900,
  _aPreviewMedia: { _aImages: [{ _sBaseUrl: "https://images.gamebanana.com/img/ss/mods", _sFile: "b.jpg", _sFile530: "530-90_b.jpg" }] },
  _aFiles: [
    { _idRow: 2, _sFile: "new.zip", _nFilesize: 10, _tsDateAdded: 800, _sMd5Checksum: "aa", _sAvResult: "clean", _aAnalysisWarnings: { contains_exe: ["x", "y"] } },
    { _idRow: 1, _sFile: "old.zip", _nFilesize: 9, _tsDateAdded: 500, _bIsArchived: true },
  ],
  _aGame: { _idRow: 19567, _sName: "Zenless Zone Zero" },
  _aCategory: { _idRow: 50548, _sName: "Severian Lowell" }, _aSuperCategory: { _idRow: 30305, _sName: "Character Skins" },
  _aContentRatings: { sa: "Skimpy Attire" }, _sInitialVisibility: "warn", _sVersion: "v3", _nUpdatesCount: 2,
};

describe("modPage and queueing", () => {
  it("builds a queue request from the newest file", async () => {
    stubFetch([[/Mod\/527935\/ProfilePage/, profile], [/Mod\/Categories/, chars]]);
    const m = await modPage(527935);
    expect(m?.character).toBe("Severian Lowell");
    expect(m?.files.map((f) => f.id)).toEqual([2, 1]);
    expect(m?.files[0]?.warnings).toEqual(["Has program files (2)"]);
    expect(m?.files[1]?.archived).toBe(true);
    const req = buildRequest("zzz", m!, m!.files[0]!, "abc");
    expect(req.meta.source).toMatchObject({ site: "gamebanana", modId: 527935, fileId: 2, remoteUpdated: 800 });
    expect(req.meta.previewUrl).toBe("https://images.gamebanana.com/img/ss/mods/530-90_b.jpg");
    expect(req.meta.replaces).toBe("abc");
    expect(req.meta.nsfw).toBe(true);
  });
});

describe("hasNewerFile", () => {
  const mod = (remoteUpdated: number | null, fileId: number | null): ModEntry => ({
    id: "x", game: "zzz", name: "x", folder: "x", relPath: "x", path: "x", enabled: true, character: null, group: null,
    source: { site: "gamebanana", modId: 1, fileId, url: "", submitter: null, fileName: null, remoteUpdated },
    version: null, installedAt: 1000, sizeBytes: 0, fileCount: 0, iniCount: 0, preview: null, tags: [], notes: null,
    favorite: false, nsfw: false, hasKeys: false, conflicts: 0, updateAvailable: false,
  });
  it("needs a non-archived file a minute newer", () => {
    expect(hasNewerFile(mod(500, 1), [{ id: 2, added: 600, archived: false }])).toBe(true);
    expect(hasNewerFile(mod(500, 1), [{ id: 2, added: 540, archived: false }])).toBe(false);
    expect(hasNewerFile(mod(500, 1), [{ id: 2, added: 900, archived: true }])).toBe(false);
    expect(hasNewerFile(mod(null, null), [{ id: 2, added: 1100, archived: false }])).toBe(true);
    expect(hasNewerFile(mod(500, 2), [{ id: 2, added: 900, archived: false }])).toBe(false);
  });
  it("doesn't count a Blender file added later", () => {
    expect(hasNewerFile(mod(500, 1), [{ id: 2, added: 9000, archived: false, name: "enhanced_xingqiu_blend.7z", description: "Blend File" }])).toBe(false);
  });
});

describe("picking the file to install", () => {
  const file = (id: number, name: string, description: string, added: number, archived = false): GbFile =>
    ({ id, name, description, added, size: 1, downloads: 0, md5: null, downloadUrl: `https://gamebanana.com/dl/${id}`, analysis: "clean", archived });
  const page = (files: GbFile[]) => ({ files } as unknown as GbMod);

  it("knows Blender and other source files by name or description", () => {
    expect(isSourceFile({ name: "enhanced_xingqiu_blend.7z", description: "" })).toBe(true);
    expect(isSourceFile({ name: "xingqiu.7z", description: "Blend File" })).toBe(true);
    expect(isSourceFile({ name: "Furina Source Files.zip", description: "" })).toBe(true);
    expect(isSourceFile({ name: "x.zip", description: "Includes the .blend for editing" })).toBe(true);
    expect(isSourceFile({ name: "enhanced_outfit_v111_raziel_.7z", description: "Fixed forgotten VG" })).toBe(false);
    expect(isSourceFile({ name: "BlendedHair.zip", description: "Model fix for 5.2" })).toBe(false);
    expect(isSourceFile({ name: "x.zip", description: "Source: my twitter" })).toBe(false);
  });

  it("takes the newest mod file over a newer Blender file, and offers the rest after it", () => {
    const outfit = file(1, "enhanced_outfit_v111_raziel_.7z", "Fixed forgotten VG", 100);
    const blend = file(2, "enhanced_xingqiu_blend.7z", "Blend File", 200);
    const old = file(3, "enhanced_outfit_v100.7z", "", 50, true);
    const m = { ...page([blend, outfit, old]), id: 9, name: "Enhanced Xingqiu", images: [], image: null, character: null, category: null, submitter: null, url: "", version: null, nsfw: false } as unknown as GbMod;
    expect(bestFile(m)?.id).toBe(1);
    const req = buildRequest("gi", m, outfit, undefined, [outfit, blend]);
    expect(req.alternates?.map((a) => a.fileId)).toEqual([2]);
    expect(buildRequest("gi", m, outfit).alternates).toEqual([]);
    // only a Blender file: it is still the one to take
    expect(bestFile(page([blend]))?.id).toBe(2);
  });
});

// ── added with the BROWSE redesign ──

describe("gbLinkTarget", () => {
  it("knows mod and member links", () => {
    expect(gbLinkTarget("https://gamebanana.com/mods/42")).toEqual({ mod: 42 });
    expect(gbLinkTarget("https://gamebanana.com/mods/download/637020#FileInfo_1821114")).toEqual({ mod: 637020 });
    expect(gbLinkTarget("https://gamebanana.com/members/7?x=1")).toEqual({ member: 7 });
    expect(gbLinkTarget("https://gamebanana.com/mods/cats/30305")).toBeNull();
    expect(gbLinkTarget("https://example.com/mods/42")).toBeNull();
  });
});

const rec = (id: number, ageDays: number, likes: number, submitter = 1) => ({
  _idRow: id, _sModelName: "Mod", _sName: `mod ${id}`, _tsDateAdded: Math.floor(Date.now() / 1000 - ageDays * 86400),
  _aSubmitter: { _idRow: submitter, _sName: `member ${submitter}` }, _nLikeCount: likes, _nViewCount: likes * 80, _nPostCount: 0,
});

describe("listMods week and month", () => {
  it("gathers the newest pages until the window ends and sorts by attention", async () => {
    const page1 = { _aMetadata: { _nRecordCount: 400, _bIsComplete: false }, _aRecords: [rec(11, 1, 5), rec(12, 3, 50), rec(13, 6, 20)] };
    const page2 = { _aMetadata: { _nRecordCount: 400, _bIsComplete: false }, _aRecords: [rec(14, 6.5, 80), rec(15, 9, 999)] };
    const f = stubFetch([[/Generic_Game\]=4242.*/, null], [/Mod\/Categories/, []]]);
    f.mockImplementation(async (url: string) => {
      const body = /_nPage=1&/.test(url) ? page1 : /_nPage=2&/.test(url) ? page2 : { _aMetadata: { _bIsComplete: true }, _aRecords: [] };
      return { ok: true, status: 200, json: async () => body } as Response;
    });
    const r = await listMods({ gbGameId: 4242, page: 1, perPage: 30, sort: "week" });
    expect(r.items.map((c) => c.id)).toEqual([14, 12, 13, 11]);
    expect(r.complete).toBe(true);
    // page 3 was never asked for: page 2 already reached mods older than a week
    expect(f.mock.calls.some(([u]) => /_nPage=3&/.test(String(u)))).toBe(false);
  });
});

describe("listByCreators", () => {
  it("merges each member's mods, newest first, without repeats", async () => {
    stubFetch([
      [/Generic_Submitter\]=501/, { _aMetadata: { _bIsComplete: true }, _aRecords: [rec(21, 2, 1, 501), rec(22, 10, 1, 501)] }],
      [/Generic_Submitter\]=502/, { _aMetadata: { _bIsComplete: true }, _aRecords: [rec(23, 1, 1, 502), rec(21, 2, 1, 501)] }],
      [/Mod\/Categories/, []],
    ]);
    const r = await listByCreators([501, 502], { gbGameId: 4343, sort: "newest" });
    expect(r.items.map((c) => c.id)).toEqual([23, 21, 22]);
  });
});

describe("the Trending score", () => {
  const now = 2_000_000_000;
  const mod = (ageHours: number, likes: number, views = likes * 60, featured = false) => ({ likes, views, comments: 0, added: now - ageHours * 3600, featured });
  // zzz in November 2026: the top fifth of outfits is on track for about 400, the median for about 156
  const zzz = { bar: 400, median: 156 };
  it("keeps a day-old mod with 30 likes by a creator whose mods stay under 100 likes out", () => {
    // "Female Seth": 30 likes and 2,390 views at 22 hours; the creator's other mods sit around 88
    expect(hqScore(mod(22.5, 30, 2390), zzz, 88, now)).toBeLessThan(HQ_PASS);
    expect(hqScore(mod(22.5, 30, 2390), zzz, null, now)).toBeLessThan(HQ_PASS);
  });
  it("lets mods that took off through early", () => {
    // 541 likes and 6,269 views in 23 hours by an unknown creator
    expect(hqScore(mod(22.7, 541, 6269), zzz, null, now)).toBeGreaterThanOrEqual(HQ_PASS);
    // 783 likes at three days by a creator whose mods usually do very well
    expect(hqScore(mod(78, 783, 12487), zzz, 1206, now)).toBeGreaterThanOrEqual(HQ_PASS);
  });
  it("trusts a strong record for an hour-old mod, and only a strong one", () => {
    expect(hqScore(mod(1, 2, 50), zzz, 1200, now)).toBeGreaterThanOrEqual(HQ_PASS);
    expect(hqScore(mod(1, 2, 50), zzz, 300, now)).toBeLessThan(HQ_PASS);
    expect(hqScore(mod(1, 2, 50), zzz, null, now)).toBeLessThan(HQ_PASS);
  });
  it("judges month-old mods by their own numbers", () => {
    expect(hqScore(mod(24 * 30, 100, 5000), zzz, 2000, now)).toBeLessThan(HQ_PASS);
    expect(hqScore(mod(24 * 30, 400, 15000), zzz, 50, now)).toBeGreaterThanOrEqual(HQ_PASS);
    // featured helps a mod near the bar
    expect(hqScore(mod(24 * 30, 230, 9000, true), zzz, null, now)).toBeGreaterThan(hqScore(mod(24 * 30, 230, 9000), zzz, null, now));
  });
  it("scales with the game: the same numbers pass in a small game, not in a big one", () => {
    expect(hqScore(mod(24 * 10, 120, 6000), { bar: 150, median: 60 }, null, now)).toBeGreaterThanOrEqual(HQ_PASS);
    expect(hqScore(mod(24 * 10, 120, 6000), { bar: 600, median: 200 }, null, now)).toBeLessThan(HQ_PASS);
  });
  it("carries a creator's record to a game they're new to, scaled to its bar", () => {
    // top of zzz (twice its bar), so-so in gi (half its bar), first mod in ww whose bar is 150
    const records = { "19567:7": { r: 800, at: 0 }, "8552:7": { r: 600, at: 0 }, "20357:7": { r: null, at: 0 }, "19567:8": { r: 900, at: 0 } };
    const bars: Record<number, number> = { 19567: 400, 8552: 1200 };
    const barOf = (g: number) => bars[g] ?? null;
    expect(borrowedRecord(records, barOf, 20357, 7, 150)).toBe(300);
    // no other game knows them, or the only one has no bar kept
    expect(borrowedRecord(records, barOf, 20357, 9, 150)).toBeNull();
    expect(borrowedRecord({ "1:7": { r: 500, at: 0 } }, barOf, 20357, 7, 150)).toBeNull();
    // with that record a fresh mod with few likes shows; without it, it waits
    const ww = { bar: 150, median: 60 };
    expect(hqScore(mod(1, 1, 20), ww, 300, now)).toBeGreaterThanOrEqual(HQ_PASS);
    expect(hqScore(mod(1, 1, 20), ww, null, now)).toBeLessThan(HQ_PASS);
  });
  it("collects most attention in the first days", () => {
    expect(hqShape(0)).toBe(0);
    expect(hqShape(1)).toBeGreaterThan(0.4);
    expect(hqShape(1)).toBeLessThan(0.6);
    expect(hqShape(7)).toBeGreaterThan(0.75);
    expect(hqShape(30)).toBeCloseTo(1, 1);
  });
});

describe("kindOf", () => {
  const skin = (name: string, category: string, software?: string[]) => kindOf({ name, root: "Skins", category, isCharacter: true, software });
  it("tells outfits from texture edits", () => {
    expect(skin("Danica Darker Recolor", "Danica")).toBe("texture");
    expect(skin("Claret Eye Recolour", "Claret Flint")).toBe("texture");
    expect(skin("arlecchino makeup", "Arlecchino")).toBe("texture");
    expect(skin("Tanned Xiao", "Xiao")).toBe("texture");
    expect(skin("[Tex] Ellen Joe SHINING ERIDU (FES Animation CM)", "Ellen Joe")).toBe("texture");
    expect(skin("severian but black", "Severian")).toBe("texture");
    expect(skin("Dainsleif with Official 2k Textures", "Dainsleif")).toBe("texture");
    expect(skin("felixstrum's caelus", "Caelus", ["Paint.NET", "Photoshop"])).toBe("texture");
    expect(skin("Velina - Deathblow (New skirt+color)", "Velina Airgid")).toBe("outfit");
    expect(skin("Rina Thicc + Makeup", "Alexandrina Sebastiane")).toBe("outfit");
    expect(skin("Cozy Winter Freminet (+ Serpent Spine Recolour)", "Freminet")).toBe("outfit");
    expect(skin("Purple Sister over Remielle", "Remielle Dan")).toBe("outfit");
    expect(skin("Burnice White", "Burnice White")).toBe("outfit");
    expect(skin("Black Swan", "Black Swan")).toBe("outfit");
    expect(skin("Mysterious Mommy - Remielle - v1.3.1-Full Fix 3.2", "Remielle Dan")).toBe("outfit");
    expect(skin("Alice over Yanfei", "Yanfei", ["Blender", "Paint.NET"])).toBe("outfit");
    expect(skin("Office Velina", "Velina Airgid")).toBe("outfit");
  });
  it("sorts the other categories", () => {
    expect(kindOf({ name: "Censor Remover & No Outlines", root: "Other/Misc", category: null, isCharacter: false })).toBe("tool");
    expect(kindOf({ name: "ZZMI RabbitFX - Glow FX + Censor Remover", root: "Other/Misc", category: null, isCharacter: false })).toBe("tool");
    expect(kindOf({ name: "Tsaritsa's Gown", root: "Other/Misc", category: null, isCharacter: false })).toBe("other");
    expect(kindOf({ name: "Belle's Shelf - Toy Collection [1.2 FIXED]", root: "Other/Misc", category: null, isCharacter: false })).toBe("other");
    expect(kindOf({ name: "Zenless Reshade Zero [CompleteRT][UI FIX 1.1]", root: "Other/Misc", category: null, isCharacter: false })).toBe("tool");
    expect(kindOf({ name: "Banner Filter v3.1", root: "UI", category: null, isCharacter: false })).toBe("ui");
    expect(kindOf({ name: "Polar Star over Aqua Simulacra", root: "Skins", category: "Bows", isCharacter: false })).toBe("weapon");
    expect(kindOf({ name: "Eous Drip", root: "Bangboo Skins", category: "Eous", isCharacter: false })).toBe("other");
    expect(kindOf({ name: "Odette Skill Gooner Mod", root: "Objects", category: null, isCharacter: false })).toBe("other");
  });
});

describe("the character list", () => {
  it("fetches again when a mod names a character it lacks", async () => {
    // the list from the listMods test is kept; ten minutes later a mod shows a new character
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(Date.now() + 11 * 60_000);
    const grown = [...chars, { _idRow: 60001, _sName: "Somebody New", _sIconUrl: "https://images.gamebanana.com/y.png" }];
    const f = stubFetch([[/Mod\/527937\/ProfilePage/, { ...profile, _idRow: 527937, _aCategory: { _idRow: 60001, _sName: "Somebody New" } }], [/Mod\/Categories\?_idCategoryRow=30305/, grown]]);
    const heard: string[] = [];
    const off = onCharacters((g) => heard.push(g));
    const m = await modPage(527937);
    expect(m?.character).toBe("Somebody New");
    await new Promise((r) => setTimeout(r, 0));
    off();
    vi.useRealTimers();
    expect(f.mock.calls.some(([u]) => /Mod\/Categories\?_idCategoryRow=30305/.test(String(u)))).toBe(true);
    expect(heard).toEqual(["zzz"]);
    expect((await characterList("zzz")).map((c) => c.name)).toContain("Somebody New");
  });
});

describe("the Ripe sort", () => {
  it("reads enough feed pages to fill a page of the list, mods only", async () => {
    const feed = (p: number) => ({ _aMetadata: { _nRecordCount: 100, _bIsComplete: false },
      _aRecords: [rec(p * 10 + 1, 1, 5), rec(p * 10 + 2, 2, 5), { _idRow: p * 10 + 3, _sModelName: "Request", _sName: "a request" }] });
    const f = stubFetch([]);
    f.mockImplementation(async (url: string) => {
      const m = /Game\/4545\/Subfeed\?_nPage=(\d+)&_sSort=default&_csvModelInclusions=Mod/.exec(url);
      const body = m ? feed(Number(m[1])) : [];
      return { ok: true, status: 200, json: async () => body } as Response;
    });
    // 30 a page is two feed pages of 15, so the list's second page is feed pages 3 and 4
    const r = await listMods({ gbGameId: 4545, page: 2, perPage: 30, sort: "ripe" });
    expect(r.items.map((c) => c.id)).toEqual([31, 32, 41, 42]);
    expect(r.total).toBe(100);
    expect(r.complete).toBe(false);
  });
  it("goes by the latest changed in a category, where the feed can't go", async () => {
    const f = stubFetch([[/Mod\/Index.*_sSort=Generic_LatestModified.*Generic_Category\]=77/, { _aMetadata: { _bIsComplete: true }, _aRecords: [rec(51, 1, 1)] }]]);
    const r = await listMods({ gbGameId: 4545, page: 1, perPage: 30, sort: "ripe", categoryId: 77 });
    expect(r.items.map((c) => c.id)).toEqual([51]);
    expect(f.mock.calls.some(([u]) => /Subfeed/.test(String(u)))).toBe(false);
  });
});

describe("topMods", () => {
  it("keeps mods only and fills their cards from Mod/Multi", async () => {
    const tops = [
      { _idRow: 61, _sModelName: "Mod", _sName: "top today", _sPeriod: "today", _sImageUrl: "https://images.gamebanana.com/img/ss/mods/800-90_t.jpg",
        _sInitialVisibility: "hide", _nLikeCount: 9, _aSubmitter: { _idRow: 3, _sName: "maker" } },
      { _idRow: 62, _sModelName: "Wip", _sName: "a work in progress", _sPeriod: "week" },
      { _idRow: 63, _sModelName: "Mod", _sName: "top this week", _sPeriod: "week", _nLikeCount: 4 },
      { _idRow: 64, _sModelName: "Mod", _sName: "an unknown span", _sPeriod: "decade" },
    ];
    stubFetch([[/Game\/4646\/TopSubs/, tops], [/Mod\/Multi\?_csvRowIds=61,63&/, [{ ...rec(61, 0.2, 9), _nViewCount: 700 }]]]);
    const r = await topMods(4646);
    expect(r.map((x) => [x.period, x.card.id])).toEqual([["today", 61], ["week", 63]]);
    // 61 came back from Mod/Multi and keeps TopSubs' adult mark; 63 didn't and keeps what TopSubs said
    expect(r[0]!.card.views).toBe(700);
    expect(r[0]!.card.nsfw).toBe(true);
    expect(r[1]!.card.likes).toBe(4);
    expect(r[1]!.card.image).toBeNull();
  });
});

describe("imageToCover", () => {
  const base = "https://images.gamebanana.com/img/ss/mods/";
  const wide = { full: `${base}a.jpg`, s100: `${base}100-90_a.jpg`, s220: `${base}220-90_a.jpg`, s530: `${base}530-90_a.jpg`, width: 530, height: 265 };
  it("picks the smallest copy that covers the box", () => {
    // a 2:1 picture in a 16:11 box is drawn at the box's height: 200 px wide needs about 275
    expect(imageToCover({ ...wide, width: 530, height: 400 }, 200, 137)).toBe(wide.s220);
    expect(imageToCover(wide, 200, 137)).toBe(wide.s530);
    expect(imageToCover(wide, 80, 50)).toBe(wide.s100);
  });
  it("never falls back to the full picture when a copy exists", () => {
    expect(imageToCover(wide, 1600, 1100)).toBe(wide.s530);
    expect(imageToCover({ ...wide, s800: `${base}800-90_a.jpg` }, 1600, 1100)).toBe(`${base}800-90_a.jpg`);
    expect(imageToCover({ full: `${base}b.jpg` }, 300, 200)).toBe(`${base}b.jpg`);
    expect(imageToCover(null, 300, 200)).toBeUndefined();
  });
});
