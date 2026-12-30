// Tests for the GameBanana helpers that don't need a DOM: links, list parsing, update checks.
import { afterEach, describe, expect, it, vi } from "vitest";
import { fileTitle, goesInMods, piecesOf, HQ_PASS, downloadSizes, downloadTotal, otherLooks, bestFile, filesToPick, queueDirectFile, takePickedOf, borrowedRecord, buildRequest, characterList, creatorPages, fileSet, isSourceFile, gbLinkTarget, hasNewerFile, hqScore, hqShape, imageToCover, kindOf, listByCreators, listMods, modPage, nameClose, neededMods, onCharacters, parseGbLink, parseSources, passwordsIn, queueModFile, topMods, updateFile, versionsOf, wordsFirst } from "./gamebanana";
import { queue, type ModEntry, type QueueItem } from "./api";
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

describe("wordsFirst", () => {
  const card = (name: string, character: string | null = null, by = "Somebody") => ({ name, character, category: null, submitter: { id: 1, name: by } }) as unknown as Parameters<typeof wordsFirst>[0][number];
  it("puts the mod named that way before the ones that lack a word, in GameBanana's order otherwise", () => {
    const list = [card("Caesar Beach"), card("Biker outfit", "Caesar", "OriginalModder"), card("Original skirt"), card("Caesar Original (Old) Design Outfit"), card("Caesar's cape"), card("The original caesar")];
    expect(wordsFirst(list, "caesar  Original").map((c) => c.name)).toEqual(["Caesar Original (Old) Design Outfit", "The original caesar", "Biker outfit", "Caesar Beach", "Original skirt", "Caesar's cape"]);
    expect(wordsFirst(list, "nothing here").map((c) => c.name)).toEqual(list.map((c) => c.name));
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

describe("a mod that is somewhere else", () => {
  const file = (name: string, size: number, description = ""): GbFile =>
    ({ id: size, name, description, added: 1, size, downloads: 0, md5: null, downloadUrl: "", analysis: "clean", archived: false });
  const page = (sources: unknown, ...files: GbFile[]) => ({ files, sources: parseSources(sources) } as unknown as GbMod);
  const there = [{ url: "https://github.com/a/b/releases", description: "github" }, { url: "https://sourceforge.net/projects/b/", description: "source forge" }];

  it("lists the author's links, each once, by their words or the site's name", () => {
    expect(parseSources(there)).toEqual([{ url: "https://github.com/a/b/releases", host: "github.com", label: "github" }, { url: "https://sourceforge.net/projects/b/", host: "sourceforge.net", label: "source forge" }]);
    expect(parseSources([{ url: "https://www.mega.nz/file/x" }, { url: "https://www.mega.nz/file/x" }, { url: "https://example.org/x" }]).map((s) => s.label)).toEqual(["MEGA", "example.org"]);
    // a link that names another site than it leads to, one that isn't a page, and none
    expect(parseSources([{ url: "https://evil.example/x", description: "https://github.com/a/b" }, { url: "https://evil.example/y", description: "github.com" }]).map((s) => s.label)).toEqual(["evil.example", "evil.example"]);
    expect(parseSources([{ url: "javascript:alert(1)" }, { url: "file:///c:/x" }, {}, null])).toEqual([]);
    expect([parseSources(null), parseSources(undefined)]).toEqual([[], []]);
  });

  it("isn't the file that only says so", () => {
    for (const n of ["please_use_alternate_file_sources.zip", "go_to_alt_file_link_to_download.zip", "download-link.rar", "dl_link.rar", "dontdownload_86d03.rar", "please_download_from_github.zip"]) {
      expect(bestFile(page(there, file(n, 200))), n).toBeNull();
      // without another place, or with a mod's size, it is what there is
      expect(bestFile(page([], file(n, 200)))?.name, n).toBe(n);
      expect(bestFile(page(there, file(n, 4_000_000)))?.name, n).toBe(n);
    }
    // small mods of a page with links stay what Install takes
    for (const n of ["hide_on-screen_uid_1-4.zip", "sanhua-skill-hide-26.7z", "frover_-_alternative_outfit.zip"]) expect(bestFile(page(there, file(n, 300)))?.name, n).toBe(n);
    expect(bestFile(page(there, file("dl_link.rar", 160), file("outfit.zip", 9_000_000)))?.name).toBe("outfit.zip");
  });
});

// pages as they are on GameBanana, names changed
describe("pages with several files", () => {
  const D = 86400;
  const f = (id: number, name: string, description: string, added: number, size: number, downloads = 0): GbFile =>
    ({ id, name, description, added, size, downloads, md5: null, downloadUrl: `https://gamebanana.com/dl/${id}`, analysis: "clean", archived: false });
  const page = (files: GbFile[]) => ({ files } as unknown as GbMod);
  const names = (l: GbFile[]) => l.map((x) => x.name);

  it("takes the look most players take of those that came out together", () => {
    expect(bestFile(page([f(1, "fox_default.zip", "", 100 * D, 30e6, 2076), f(2, "fox_yellow.zip", "yellow version", 100 * D + 900, 30e6, 253)]))?.id).toBe(1);
    // an older version isn't it, however often it was downloaded
    expect(bestFile(page([f(1, "fox_v1.zip", "", 10 * D, 30e6, 9000), f(2, "fox_v2.zip", "", 100 * D, 30e6, 100)]))?.id).toBe(2);
  });

  it("passes over a small patch, textures and pictures beside the mod", () => {
    expect(bestFile(page([f(1, "abs.zip", "", 10 * D, 38e6, 900), f(2, "patch_1-1_ini_files.zip", "mod.ini files with updated hashes", 40 * D, 9000, 300)]))?.id).toBe(1);
    expect(bestFile(page([f(1, "bar_icons.zip", "", 10 * D, 266e3, 714), f(2, "bar_icons_screenshots.zip", "Screenshots Only", 11 * D, 8e6, 78)]))?.id).toBe(1);
    // a small library stays what it is next to its bigger examples
    expect(bestFile(page([f(1, "examples_03249.zip", "", 10 * D, 8e6, 17000), f(2, "glow-main_443fc.zip", "7.3", 900 * D, 29e3, 1400)]))?.id).toBe(2);
    expect(bestFile(page([f(1, "showcase.zip", "", 10 * D, 3e6, 3000), f(2, "v710.zip", "Main file", 400 * D, 9e3, 28000)]))?.id).toBe(2);
  });

  it("passes over a file that goes over another one of the page, or needs it", () => {
    const main = f(1, "tea_with_bottle.rar", "With bottle", 100 * D - 9, 15e6, 2193);
    for (const says of ["You MUST OVERWRITE the other versions with this one", "Paste these over the main files", "put this on top of the original mod", "requires base mod to work",
      "Requires the main files and RabbitFX 6.2+", "uses the updated version ORIGINAL MOD REQUIRED!!!", "You need the glasses, needs the other file"]) {
      expect(bestFile(page([main, f(2, "tea_new_hat.rar", says, 100 * D, 10e6, 4080)]))?.id, says).toBe(1);
    }
    // a mod that needs something of another page, or says what it leaves alone, is one
    for (const says of ["Requires XXMI Launcher", "Main Files - Required for alterations", "smaller, doesn't overwrite the head", "Put it in your Mods folder", "Fur over the coat", ""]) {
      expect(bestFile(page([main, f(2, "tea_new_hat.rar", says, 100 * D, 10e6, 4080)]))?.id, says).toBe(2);
    }
    // nothing else there: the mod it goes over is on another page
    expect(bestFile(page([f(1, "dds.rar", "requires base mod", 100 * D, 10e6, 9)]))?.id).toBe(1);
  });

  it("puts a new .ini for the game's last update over the main file", async () => {
    const m = { ...page([f(1, "abs.zip", "", 10 * D, 38e6, 900), f(2, "patch_1-1_ini_files.zip", "for version 1.1", 40 * D, 9000, 300), f(3, "patch_1-2_ini_files.zip", "for version 1.2", 80 * D, 9000, 200), f(4, "golden_eyes.zip", "optional", 90 * D, 9000, 10)]), id: 9, name: "Abs", images: [], image: null, character: null, category: null, submitter: null, url: "", version: null, nsfw: false } as unknown as GbMod;
    const sent = vi.spyOn(queue, "add").mockImplementation(async (r) => ({ id: 1, req: r }) as unknown as QueueItem);
    await queueModFile("ef", m, bestFile(m)!, undefined, true);
    expect(sent.mock.calls.map(([r]) => [r.fileId, r.then?.map((x) => [x.fileId, x.name]), r.meta.others])).toEqual([[1, [[3, "Abs (fix)"]], false]]);
    // the patch waits for the main file, and a page of nothing but small ones has none
    sent.mockClear();
    await queueModFile("ef", m, m.files[2]!);
    await queueModFile("ww", { ...m, files: [f(4, "hide_wings.zip", "", D, 4600), f(5, "hide_glide.zip", "", D, 1800)] }, f(5, "hide_glide.zip", "", D, 1800));
    expect(sent.mock.calls.map(([r]) => r.meta.others)).toEqual([true, false]);
    sent.mockRestore();
  });

  it("queues a file of another site as one of the mod's page, by its link", async () => {
    const m = { ...page([]), id: 9, name: "Coat", images: [], image: null, character: "Ellen Joe", category: null, submitter: null, url: "", version: null, nsfw: false } as unknown as GbMod;
    const sent = vi.spyOn(queue, "add").mockImplementation(async (r) => ({ id: 1, req: r }) as unknown as QueueItem);
    await queueModFile("ss", m, f(3, "coat_red.zip", "", D, 9e6), "old", false, undefined, true);
    await queueModFile("ss", m, f(3, "coat_red.zip", "", D, 9e6), "old", true);
    expect(sent.mock.calls.map(([r]) => r.swap)).toEqual([true, false]);
    sent.mockClear();
    await queueDirectFile("ss", m, { name: "coat.zip", url: "https://github.com/a/coat/releases/download/v1/coat.zip", size: null, added: 500 }, "old");
    expect(sent.mock.calls[0]![0]).toMatchObject({ gbModId: 9, fileId: 0, url: "https://github.com/a/coat/releases/download/v1/coat.zip", fileName: "coat.zip", size: 0, main: null, swap: true,
      meta: { name: "Coat", character: "Ellen Joe", replaces: "old", source: { site: "gamebanana", modId: 9, fileId: null, fileName: "coat.zip", remoteUpdated: 500 } } });
    sent.mockRestore();
  });

  it("tells the files that go together from the versions of one thing", async () => {
    // what GameBanana lists inside each: folders are objects, their files arrays
    const inside: Record<number, unknown> = {
      11: { coat: ["CoatBody.ib", "CoatBodyBlend.buf", "CoatDiffuse.dds", "coat.ini"] },
      12: { coat_red: ["CoatBody.ib", "CoatBodyBlend.buf", "RedDiffuse.dds", "coat.ini"] },
      13: { sword: ["CoatSwordA.ib", "CoatSwordBlend.buf", "SwordDiffuse.dds", "sword.ini"] },
      14: { "0": "coat.ini" },
    };
    vi.stubGlobal("fetch", async (url: string) => { const l = inside[Number(url.split("/").pop())]; return { ok: true, status: 200, json: async () => (l ? { _aArchiveFileTree: l } : {}) }; });
    const m = page([f(11, "coat.zip", "Only works with XXMI", 10 * D, 12e6), f(12, "coat_red.zip", "", 10 * D, 12e6), f(13, "coat_swords.zip", "Only works with XXMI", 10 * D, 4e6), f(14, "toggle.zip", "", 10 * D, 3e3),
      f(15, "coat_hat.zip", "Optional add-on", 10 * D, 2e6), f(16, "coat_blue.zip", "", 10 * D, 12e6), f(17, "coat_blend.zip", "Blend file", 10 * D, 40e6)]);
    // the red one shares the model; the swords and the lone .ini go along. Two that GameBanana didn't look into go by their words
    expect([...await versionsOf(m, [11])]).toEqual([[12, 11], [13, null], [14, null], [15, null], [16, 11]]);
    // with both in, a file is a version of the one it is like
    expect((await versionsOf(m, [13, 11])).get(12)).toBe(11);
    expect((await versionsOf(m, [13])).get(12)).toBeNull();
    expect((await versionsOf(m, [99])).size).toBe(0);
  });

  it("remembers out of how many files it picked one, once", async () => {
    const m = { ...page([f(1, "coat.zip", "", 10 * D, 38e6, 900), f(2, "coat_red.zip", "", 10 * D, 38e6, 90), f(3, "coat_blend.zip", "Blend File", 10 * D, 90e6, 9)]), id: 9, name: "Coat", images: [], image: null, character: null, category: null, submitter: null, url: "", version: null, nsfw: false } as unknown as GbMod;
    const sent = vi.spyOn(queue, "add").mockImplementation(async (r) => ({ id: 1, req: r }) as unknown as QueueItem);
    expect(filesToPick(m)).toBe(2);
    await queueModFile("ss", m, bestFile(m)!, undefined, true);
    expect([takePickedOf(9), takePickedOf(9)]).toEqual([2, null]);
    // one the player picked from the list needs no word about the others
    await queueModFile("ss", m, bestFile(m)!, undefined, true);
    await queueModFile("ss", m, m.files[1]!);
    expect(takePickedOf(9)).toBeNull();
    sent.mockRestore();
  });

  it("sends the main file along with one picked beside it, and nothing the virus scan flagged", async () => {
    const m = { ...page([f(1, "coat.zip", "", 10 * D, 38e6, 900), f(2, "coat_red.zip", "red textures", 11 * D, 5e6, 90), f(3, "coat_new.zip", "", 12 * D, 38e6, 9000)]), id: 9, name: "Coat", images: [], image: null, character: null, category: null, submitter: null, url: "", version: null, nsfw: false } as unknown as GbMod;
    m.files[2]!.flagged = true;
    const sent = vi.spyOn(queue, "add").mockImplementation(async (r) => ({ id: 1, req: r }) as unknown as QueueItem);
    await queueModFile("ss", m, m.files[1]!);
    await queueModFile("ss", m, bestFile(m)!, undefined, true);
    expect(sent.mock.calls.map(([r]) => [r.fileId, r.main?.fileId ?? null, r.alternates?.map((x) => x.fileId)])).toEqual([[2, 1, []], [1, null, [2]]]);
    await expect(queueModFile("ss", m, m.files[2]!)).rejects.toThrow("virus scan found something in coat_new.zip");
    expect(sent).toHaveBeenCalledTimes(2);
    sent.mockRestore();
  });

  it("takes the file for each look, in the edition it picked", async () => {
    // as the page has them: the bought outfit's files went up seconds after the usual one's
    const yuzuha = { ...page([f(1511852, "yuzuha_-_bottom_heavy.zip", "BASE SKIN | SFW Variants Only", 9 * D, 28e6, 7844), f(1511851, "yuzuha_daylight_skin_-_bottom_heavy.zip", "BEACH SKIN | SFW Variants Only", 9 * D, 15e6, 4223),
      f(1516188, "yuzuha_-_bottom_heavy_nsfw_.zip", "BASE SKIN | NSFW Variants Included", 10 * D, 28e6, 25061), f(1516187, "yuzuha_daylight_skin_-_bottom_heavy_nsfw_.zip", "BEACH SKIN | NSFW Variants Included", 10 * D + 3, 15e6, 12413)]),
      id: 612815, name: "Yuzuha (+Beach Skin) - Bottom Heavy", character: "Yuzuha Ukinami", images: [], category: null, submitter: null, version: null } as unknown as GbMod;
    const sent = vi.spyOn(queue, "add").mockImplementation(async (r) => ({ id: 1, req: r }) as unknown as QueueItem);
    await queueModFile("zzz", yuzuha, bestFile(yuzuha)!, undefined, true);
    expect(sent.mock.calls.map(([r]) => [r.fileId, r.meta.name])).toEqual([[1516188, "Yuzuha (+Beach Skin) - Bottom Heavy"], [1516187, "Yuzuha (+Beach Skin) - Bottom Heavy (Tanuki in Broad Daylight)"]]);
    sent.mockClear();
    // one the player picked from the list comes alone
    await queueModFile("zzz", yuzuha, yuzuha.files[1]!);
    expect(sent.mock.calls.map(([r]) => r.fileId)).toEqual([1511851]);
    sent.mockRestore();
    // what is missing beside the half that is in
    expect(otherLooks("zzz", yuzuha, yuzuha.files[3]!, "tanuki-in-broad-daylight").map((l) => [l.look, l.file.id])).toEqual([["default", 1516188]]);
    const ye = { ...yuzuha, name: "YeShunguang +Skin - H Redux (Bottom Heavy|Vanilla)", character: "Ye Shunguang", files: [f(1, "ye_shunguang_-_hazeker_redux_3023d.zip", "SFW Variants Only", 10 * D, 42e6, 3920), f(2, "ye_shunguang_-_hazeker_redux_nsfw__46bb2.zip", "NSFW Variants Included", 10 * D, 42e6, 19441),
      f(3, "ye_shunguang_dress_skin_-_hazeker_redux.zip", "DRESS SKIN - SFW Variants Only", 10 * D + 1, 43e6, 1755), f(4, "ye_shunguang_dress_skin_-_hazeker_redux_nsfw_.zip", "DRESS SKIN - NSFW Variants Included", 10 * D + 1, 43e6, 10170)] };
    expect(otherLooks("zzz", ye, ye.files[2]!, "touch-of-dawnlight").map((l) => [l.look, l.file.id])).toEqual([["default", 1]]);
    expect(otherLooks("zzz", ye, ye.files[1]!).map((l) => [l.look, l.file.id])).toEqual([["touch-of-dawnlight", 4]]);
    // a page that says nothing about looks, one file with both, and a character with only the usual outfit
    expect(otherLooks("zzz", { ...ye, name: "Ye in a coat" }, ye.files[1]!)).toEqual([]);
    expect(otherLooks("zzz", ye, { id: 9, name: "ye_both.zip", description: "" })).toEqual([]);
    expect(otherLooks("zzz", { ...ye, character: "Nobody" }, ye.files[1]!)).toEqual([]);
  });

  it("knows files that only work together", () => {
    const reskin = [f(1, "ui_pre_v340.rar", "Prerequisite mod: for all UI Reskins", 10 * D, 9000), f(2, "e1_core.rar", "1/2 Core: contains configuration", 10 * D, 44e6), f(3, "e2_assets.rar", "2/2 Assets: contains textures.", 10 * D, 604e6)];
    expect(names(fileSet(page(reskin), reskin[2]!))).toEqual(["ui_pre_v340.rar", "e1_core.rar", "e2_assets.rar"]);
    const parts = [f(1, "remake_part1.rar", "", D, 1e9), f(2, "remake_part2.rar", "", D, 9e8)];
    expect(names(fileSet(page(parts), parts[0]!))).toEqual(["remake_part1.rar", "remake_part2.rar"]);
    // milestones of one mod: 0/5 to 5/5, each complete
    const steps = [f(1, "maid_5.rar", "5/5 Early Options (750 Likes)", 5 * D, 44e6), f(2, "maid_4.rar", "4/5 Wings (600 Likes)", 4 * D, 41e6), f(3, "maid.rar", "0/5 - Release (0 Likes)", D, 20e6)];
    expect(names(fileSet(page(steps), steps[0]!))).toEqual(["maid_5.rar"]);
  });

  const had = (fileName: string) => ({ site: "gamebanana", modId: 9, fileId: 1, url: "", submitter: null, fileName, remoteUpdated: 10 * D });
  it("updates to the look that is installed", () => {
    const m = page([f(5, "coat_blue_v2_1a2b3.zip", "", 60 * D, 3e7, 10), f(6, "coat_red_v2.zip", "", 60 * D + 60, 3e7, 900)]);
    const of = (fileName: string) => ({ id: "m", source: had(fileName) });
    expect(updateFile(m, of("coat_blue.zip"))?.id).toBe(5);
    expect(updateFile(m, of("coat_red.zip"))?.id).toBe(6);
    expect(updateFile(m, of("something.zip"))?.id).toBe(6);
    // the other one is in already, as a mod of its own
    expect(updateFile(m, of("something.zip"), [{ id: "n", source: { ...had("coat_red_v2.zip"), fileId: 6 } } as ModEntry])?.id).toBe(5);
  });

  it("knows what a file of shared mods has to download", async () => {
    const asked: string[] = [];
    vi.stubGlobal("fetch", async (url: string) => { asked.push(url); return { ok: true, status: 200, json: async () => [{ _idRow: 7, _aFiles: [{ _idRow: 70, _sFile: "a.zip", _nFilesize: 11_100_000 }, { _idRow: 71, _sFile: "b.zip", _nFilesize: 5 }] }] }; });
    const sizes = await downloadSizes([7, 7]);
    vi.unstubAllGlobals();
    expect(asked.length).toBe(1);
    expect(downloadTotal([{ fileId: 70 }], sizes)).toBe(11_100_000);
    // two mods of one file are one download, and one nobody knows makes the sum unknown
    expect(downloadTotal([{ fileId: 70 }, { fileId: 70 }, { fileId: 71 }], sizes)).toBe(11_100_005);
    expect([downloadTotal([{ fileId: 70 }, { fileId: 9 }], sizes), downloadTotal([{ fileId: null }], sizes), downloadTotal([], sizes)]).toEqual([0, 0, 0]);
  });

  // three pages as they are, each installed with its main button
  it("never offers an add-on as the update of a whole mod", () => {
    const pages: Array<[GbFile[], number]> = [
      [[f(2, "icon_dcf84.rar", "Replace Old One", 40 * D, 1302145, 6471), f(1, "fox_updated_ea807.rar", "", 10 * D, 47038104, 10160)], 1],
      [[f(1, "shop.zip", "", 10 * D, 3611129, 26661), f(2, "artworktextureoverride.ini.zip", "Throw the ini in with the first file!", 18 * D, 271, 17238)], 1],
      [[f(3, "glow_1cf47.rar", "Put it in the mods folder to fix the abnormal glowing of hair", 12 * D + 60, 210173, 20522), f(1, "nsfw__ddeb6.rar", "NSFW ver mod", 10 * D, 274596336, 54330), f(2, "sfw.rar", "mod", 10 * D - 9000, 163769580, 10994)], 1],
      [[f(1, "coat.zip", "Initial Release", 10 * D, 66674949, 30154), f(2, "coat_autoswitch.zip", "INI for Auto Dress Color Switch during Ultimate", 13 * D, 2176, 10639)], 1],
    ];
    for (const [files, best] of pages) {
      const m = page(files), main = bestFile(m)!, source = { ...had(main.name), fileId: main.id, remoteUpdated: main.added };
      expect(main.id).toBe(best);
      expect(hasNewerFile({ source, installedAt: 0 }, files), main.name).toBe(false);
      expect(updateFile(m, { id: "m", source })).toBeNull();
    }
    // the main file was picked, went from the page and only its icons came after: still none. A new version is one, also a small one of its name
    const gone = { source: { ...had("coat_v1.zip"), fileId: 99 }, installedAt: 0, sizeBytes: 9e7 };
    const icons = f(2, "coat_icons.zip", "Icons", 40 * D, 9e5), v2 = f(3, "coat_v2.zip", "", 30 * D, 1e6), fresh = f(4, "winter_coat.zip", "Fixed icons and shadows", 50 * D, 2e7);
    expect(hasNewerFile(gone, [icons])).toBe(false);
    expect(updateFile(page([icons, v2]), { id: "m", ...gone })?.id).toBe(3);
    expect(updateFile(page([icons, fresh]), { id: "m", ...gone })?.id).toBe(4);
  });

  it("doesn't call the looks posted with a mod an update", () => {
    const mod = { source: { modId: 1, fileId: 1, remoteUpdated: 10 * D }, installedAt: 0 } as unknown as ModEntry;
    const own = { id: 1, added: 10 * D, archived: false };
    expect(hasNewerFile(mod, [own, { id: 2, added: 10 * D + 300, archived: false }])).toBe(false);
    expect(hasNewerFile(mod, [own, { id: 2, added: 12 * D, archived: false }])).toBe(true);
    // replaced on the same day: the installed file is gone from the page
    expect(hasNewerFile(mod, [{ id: 2, added: 10 * D + 300, archived: false }])).toBe(true);
  });

  it("finds the password a page gives for its archive", () => {
    expect(passwordsIn("<b>Unzip the password：saye</b><br>more")).toEqual(["saye"]);
    expect(passwordsIn("Creating mods.password is saye.<br>解压密码saye")).toEqual(["saye"]);
    expect(passwordsIn("password=fooyet666")).toEqual(["fooyet666"]);
    expect(passwordsIn("解压密码：怮情")).toEqual(["怮情"]);
    expect(passwordsIn("Password: fEFmZF0")).toEqual(["fEFmZF0"]);
    expect(passwordsIn("去除了压缩包的密码")).toEqual([]);
    expect(passwordsIn("A coat for her")).toEqual([]);
  });

  it("tells an install what the page says, and when it says to put the files into another mod", () => {
    const m = { id: 9, name: "Fix", images: [], files: [], url: "" } as unknown as GbMod;
    const file = (description: string) => ({ id: 1, name: "a.zip", description, size: 1, added: 0 }) as unknown as GbFile;
    const meta = (descriptionHtml: string, description = "") => buildRequest("zzz", { ...m, descriptionHtml }, file(description)).meta;
    // the words of real pages
    for (const html of ["ORIGINAL MOD REQUIRED<br>&bull; replace original files with this mod", "Installation : copy or drag the folders into the ming chen mod folder and replace", "You must download the original mod and move my files into the other",
      "使用方法：解压后将face文件夹放入原mod中覆盖", "Drag that into his mod folder as well"]) expect(meta(html).intoOther, html).toBe(true);
    for (const html of ["Unzip and drop it into your Mods folder", "I replaced the original makeup with one I created myself", "Requires ORFix", "This mod is NOT an add-on, uninstall the previous mod"]) expect(meta(html).intoOther, html).toBe(false);
    expect(meta("<p>Overwrite the folder in <b>Hakuhou Ver. v1.1 (2.5fix)</b>.</p>", "New eyes").says).toBe("New eyes\n Overwrite the folder in Hakuhou Ver. v1.1 (2.5fix) .");
    expect(meta("x".repeat(20_000)).says).toHaveLength(12_000);
  });

  it("reads which mods a page needs", () => {
    const html = 'Goes over <a href="https://gamebanana.com/mods/700">Big Coat</a>, see https://gamebanana.com/mods/701 and <a href="https://gamebanana.com/mods/9">this page</a>';
    expect(neededMods(9, [["RabbitFX", "https://gamebanana.com/mods/527815"], ["Icon Fix", "https://gamebanana.com/mods/600"], ["XXMI", "https://github.com/x/y"], ["GIMI", ""]], html)).toEqual([
      { id: 600, name: "Icon Fix", required: true }, { id: 700, name: "", required: false }, { id: 701, name: "", required: false }]);
    expect(neededMods(9, [["Original mod", "https://gamebanana.com/mods/600"]], "")).toEqual([{ id: 600, name: "", required: true }]);
    expect(neededMods(9, undefined, "")).toEqual([]);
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
  it("reads every creator, the first ones at once and the rest slowly, and keeps what came when some fail", async () => {
    vi.useFakeTimers();
    const base = Date.now(), asked: Array<{ id: number; at: number }> = [], bad = new Set<number>();
    let open = 0, most = 0;
    vi.stubGlobal("fetch", vi.fn(async (u: string) => {
      const id = Number(/Generic_Submitter\]=(\d+)/.exec(u)?.[1] ?? 0);
      if (id) asked.push({ id, at: Date.now() - base });
      most = Math.max(most, ++open);
      await new Promise((r) => setTimeout(r, 100));
      open--;
      if (bad.has(id)) return new Response("{}", { status: 429 });
      return new Response(JSON.stringify(id ? { _aMetadata: { _bIsComplete: true }, _aRecords: [rec(id, 1, 1, id)] } : []));
    }));
    const read = async (ids: number[]) => {
      const pages: Array<{ n: number; at: number; failed: boolean }> = [], from = Date.now();
      const done = (async () => { for await (const p of creatorPages(ids, { gbGameId: 4343, sort: "newest" })) pages.push({ n: p.items.length, at: Date.now() - from, failed: !!p.failed }); })();
      await vi.advanceTimersByTimeAsync(60_000);
      await done;
      return pages;
    };
    const ids = Array.from({ length: 150 }, (_, i) => 70_000 + i);
    const pages = await read(ids);
    expect(new Set(asked.map((a) => a.id)).size).toBe(150);
    expect(pages.reduce((n, p) => n + p.n, 0)).toBe(150);
    expect(pages[0]!.at).toBeLessThan(500);
    expect(most).toBeLessThanOrEqual(4);
    // after the first 64 never more than 8 in 3 seconds
    const rest = asked.slice(64).map((a) => a.at);
    for (let i = 0; i < rest.length; i += 8) expect(rest.filter((x) => x >= rest[i]! && x < rest[i]! + 2_900).length).toBeLessThanOrEqual(8);
    expect(rest[rest.length - 1]! - rest[0]!).toBeGreaterThan(25_000);
    // read again a moment later nothing is asked and nothing waits
    const before = asked.length, again = await read(ids);
    expect([asked.length - before, again[again.length - 1]!.at < 100]).toEqual([0, true]);
    // one creator without an answer: the others are there. None of a group: the rest isn't asked for
    bad.add(80_003);
    expect((await read(Array.from({ length: 16 }, (_, i) => 80_000 + i))).map((p) => [p.n, p.failed])).toEqual([[7, true], [8, false]]);
    for (let i = 90_008; i < 90_016; i++) bad.add(i);
    expect((await read(Array.from({ length: 40 }, (_, i) => 90_000 + i))).map((p) => [p.n, p.failed])).toEqual([[8, false], [0, true]]);
    vi.useRealTimers();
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
  const skin = (name: string, category: string, id?: number) => kindOf({ id, name, root: "Skins", category, isCharacter: true });
  it("tells outfits from texture edits", () => {
    expect(skin("Danica Darker Recolor", "Danica")).toBe("texture");
    expect(skin("Claret Eye Recolour", "Claret Flint")).toBe("texture");
    expect(skin("arlecchino makeup", "Arlecchino")).toBe("texture");
    expect(skin("Tanned Xiao", "Xiao")).toBe("texture");
    expect(skin("[Tex] Ellen Joe SHINING ERIDU (FES Animation CM)", "Ellen Joe")).toBe("texture");
    expect(skin("Dainsleif with Official 2k Textures", "Dainsleif")).toBe("texture");
    expect(skin("Velina - Deathblow (New skirt+color)", "Velina Airgid")).toBe("outfit");
    expect(skin("Rina Thicc + Makeup", "Alexandrina Sebastiane")).toBe("outfit");
    expect(skin("Cozy Winter Freminet (+ Serpent Spine Recolour)", "Freminet")).toBe("outfit");
    expect(skin("Purple Sister over Remielle", "Remielle Dan")).toBe("outfit");
    expect(skin("Burnice White", "Burnice White")).toBe("outfit");
    expect(skin("Black Swan", "Black Swan")).toBe("outfit");
    expect(skin("Mysterious Mommy - Remielle - v1.3.1-Full Fix 3.2", "Remielle Dan")).toBe("outfit");
    expect(skin("Alice over Yanfei", "Yanfei")).toBe("outfit");
    expect(skin("Office Velina", "Velina Airgid")).toBe("outfit");
  });
  it("goes by the files when the name says nothing", () => {
    // a whole model whose only tag is "Software Used: Photoshop", and a mod that only brings textures
    expect(skin("Saint Yanagi", "Yanagi Tsukishiro", 562973)).toBe("outfit");
    expect(skin("Albedo", "Albedo", 384181)).toBe("texture");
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

describe("a page with its parts in files of their own", () => {
  const f = (id: number, name: string, more = {}) => ({ id, name, description: "", size: 9_000_000, downloads: 100 - id, added: 1_798_519_290 + id, md5: null, downloadUrl: "", analysis: null, archived: false, ...more }) as GbFile;
  const page = (id: number, name: string, files: GbFile[]) => ({ id, name, files, images: [], character: null, descriptionHtml: "" }) as unknown as GbMod;
  const coat = f(1, "01_dracaene_whalegold_maid_v10.zip"), shield = f(2, "02_dracaene_tidepearl_shield_v10.zip");
  const both = page(9001, "Dracaene | Whale Gold Maid & Tide Pearl Shield", [coat, shield]);

  it("names each file after its own part of the title", () => {
    expect([coat, shield].map((x) => fileTitle(both, x))).toEqual(["Dracaene | Whale Gold Maid", "Dracaene | Tide Pearl Shield"]);
    const cane = f(4, "velina_sword_cane.zip");
    expect(fileTitle(page(1, "Victorian Velina (Org/Thicc + Sword Cane/Hair)", [f(3, "velina_victorian_thicc.zip"), cane]), cane)).toBe("Victorian Velina | Sword Cane");
  });
  it("keeps the title of a page for one thing, and says which file it is only beside another", () => {
    const red = f(1, "ellen_coat_red_v2.zip"), blue = f(2, "ellen_coat_blue_v2_3f0a1.zip"), m = page(2, "Ellen Coat", [red, blue]);
    expect([fileTitle(m, red), fileTitle(m, blue, true)]).toEqual(["Ellen Coat", "Ellen Coat (blue)"]);
    expect(fileTitle(page(3, "Ellen Coat", [f(1, "ellen_coat.zip"), f(2, "ellen_coat_v2.zip")]), f(2, "ellen_coat_v2.zip"), true)).toBe("Ellen Coat (ellen_coat_v2)");
    expect(fileTitle(page(4, "Ellen Coat", [red]), red, true)).toBe("Ellen Coat");
  });
  it("offers the parts together, never another version nor a file without a model", async () => {
    const inside: Record<number, unknown> = { 1: { Mesh: ["Body.ib", "BodyPosition.buf"], Textures: ["Silk.dds"], "0": "coat.ini" }, 2: { Mesh: ["Clover.ib", "Pos.buf"], "0": "shield.ini" },
      3: { Mesh: ["Body.ib", "BodyPosition.buf"], Textures: ["Red.dds"] }, 5: ["fix.ini"] };
    vi.stubGlobal("fetch", async (url: string) => ({ ok: true, status: 200, json: async () => ({ _aArchiveFileTree: inside[Number(url.split("/").pop())] }) }));
    const red = f(3, "maid_red.zip"), ini = f(5, "ini_only.zip");
    expect((await piecesOf("zzz", page(9002, "Maid", [coat, shield, red, ini]), coat)).map((x) => x.id)).toEqual([2]);
    vi.unstubAllGlobals();
  });
  it("sends a tool's file to Mods when the loader is what reads it", () => {
    const is = (...n: string[]) => goesInMods(new Set(n));
    expect(is("katjiggerphysic.ini", "katjiggerphysic.hlsl", "gen_buf.py", "readme.md")).toBe(true);
    expect(is("nooutline.ini")).toBe(true);
    expect([is("fix.py"), is("d3dx.ini", "d3d11.dll"), is("mod.ini", "fixer.exe"), is("template.ini", "blender.py"), is("desktop.ini"), goesInMods(null)]).toEqual([false, false, false, false, false, false]);
  });
});
