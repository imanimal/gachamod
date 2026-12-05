// Tests for opening GameBanana and gachamod links: what each link shape reads as and what the app then does.
import { describe, expect, it } from "vitest";
import { fileIdFromLink, parseGbLink, type GbFile, type GbMod } from "./gamebanana";
import { linkGame, planLink, toolIdFromLink } from "./gbLinks";
import type { GameState, ModEntry } from "./api";

const game = (id: string, gamebananaId: number, modsDir: string | null = `D:\\XXMI\\${id}\\Mods`): GameState => ({
  id, name: id, short: id, importer: "ZZMI", xxmi: true, gamebananaId, gbCharacterCategory: null, accent: "", theme: "",
  installed: true, gameDir: null, importerDir: null, modsDir, viaXxmi: true, importerVersion: null, importerLatest: null,
  shown: true, running: false, modCount: 0, enabledCount: 0, reloadKey: "F10",
});
const ZZZ = game("zzz", 19567);
const GI = game("gi", 8552);

const file = (id: number, name: string, added: number): GbFile => ({
  id, name, size: 1000, description: "", added, downloads: 0, md5: null, downloadUrl: `https://gamebanana.com/dl/${id}`, analysis: "clean", archived: false,
});
const mod = (files: GbFile[], gameId = 19567): GbMod => ({ id: 527935, name: "Ellen Maid", files, game: { id: gameId, name: "Zenless Zone Zero" } }) as unknown as GbMod;
const entry = (id: string, fileId: number, updateAvailable = false): ModEntry => ({
  id, name: `Ellen Maid ${id}`, updateAvailable, source: { site: "gamebanana", modId: 527935, fileId, url: "", submitter: null, fileName: null, remoteUpdated: null },
}) as unknown as ModEntry;

describe("link shapes", () => {
  it("reads 1-click links however the browser hands them over", () => {
    const want = { modId: 527935, fileId: 1857996 };
    expect(parseGbLink("gachamod:https://gamebanana.com/mmdl/1857996,Mod,527935")).toEqual(want);
    expect(parseGbLink("GACHAMOD:HTTPS://GAMEBANANA.COM/MMDL/1857996,MOD,527935")).toEqual(want);
    expect(parseGbLink("gachamod://https://gamebanana.com/mmdl/1857996,Mod,527935/")).toEqual(want);
    expect(parseGbLink("gachamod:https%3A%2F%2Fgamebanana.com%2Fmmdl%2F1857996%2CMod%2C527935")).toEqual(want);
    expect(parseGbLink("  gachamod:https://www.gamebanana.com/mmdl/1857996,Mod,527935  ")).toEqual(want);
    // the gb/ shape, from a 1-click link or a Remote Install item
    expect(parseGbLink("gachamod://gb/Mod/527935/https://gamebanana.com/mmdl/1857996")).toEqual(want);
    expect(parseGbLink("gachamod://gb/Mod/527935/https%3A%2F%2Fgamebanana.com%2Fdl%2F1857996")).toEqual(want);
    expect(parseGbLink("gb/Mod/527935/https://gamebanana.com/mmdl/1857996")).toEqual(want);
    expect(parseGbLink("gachamod://gb/Mod/527935")).toEqual({ modId: 527935 });
    expect(parseGbLink("gachamod://gb/Tool/24821/https://gamebanana.com/mmdl/1857996")).toBeNull();
    expect(parseGbLink("gachamod://rdl/1234567/abc")).toBeNull();
  });
  it("turns down malformed links and other items", () => {
    expect(parseGbLink("gachamod:")).toBeNull();
    expect(parseGbLink("gachamod:https://gamebanana.com/mmdl/,Mod,")).toBeNull();
    expect(parseGbLink("gachamod:https://gamebanana.com/mmdl/abc,Mod,527935")).toBeNull();
    expect(parseGbLink("gachamod:https://gamebanana.com/mmdl/1857996,Tool,24821")).toBeNull();
    expect(parseGbLink("gachamod:https://gamebanana.com/mmdl/1857996,Sound,5")).toBeNull();
    expect(parseGbLink("https://gamebanana.com/tools/24821")).toBeNull();
    expect(parseGbLink("https://gamebanana.com/members/1")).toBeNull();
    expect(parseGbLink("https://notgamebanana.com/mods/5")).toBeNull();
    expect(parseGbLink("imm://gamebanana.com/mods/5")).toBeNull();
    expect(parseGbLink("gachamod:https%E0%A4%A")).toBeNull();
  });
  it("finds tools, so their page opens instead of an error", () => {
    expect(toolIdFromLink("gachamod:https://gamebanana.com/mmdl/1857996,Tool,24821")).toBe(24821);
    expect(toolIdFromLink("https://gamebanana.com/tools/24821?tab=files")).toBe(24821);
    expect(toolIdFromLink("gachamod:https%3A%2F%2Fgamebanana.com%2Fmmdl%2F1%2CTool%2C7")).toBe(7);
    expect(toolIdFromLink("gachamod://gb/Tool/24821/https://gamebanana.com/mmdl/1857996")).toBe(24821);
    expect(toolIdFromLink("gb/Tool/24821/https://gamebanana.com/mmdl/1857996")).toBe(24821);
    expect(toolIdFromLink("gachamod://gb/Mod/24821/https://gamebanana.com/mmdl/1857996")).toBeNull();
    expect(toolIdFromLink("https://gamebanana.com/tools/0")).toBeNull();
    expect(toolIdFromLink("https://gamebanana.com/mods/24821")).toBeNull();
    expect(toolIdFromLink("https://gamebanana.com/tools/cats/1")).toBeNull();
  });
  it("tells a bare file link apart", () => {
    expect(fileIdFromLink("https://gamebanana.com/dl/1857996")).toBe(1857996);
    expect(parseGbLink("https://gamebanana.com/dl/1857996")).toBeNull();
  });
});

describe("which game a link is for", () => {
  it("is the mod's own game, set up or not", () => {
    expect(linkGame(mod([]), [GI, ZZZ], GI)).toEqual({ kind: "game", game: ZZZ });
    const bare = game("zzz", 19567, null);
    expect(linkGame(mod([]), [GI, bare], GI)).toEqual({ kind: "game", game: bare });
  });
  it("names a game gachamod doesn't have", () => {
    const celeste = { game: { id: 6460, name: "Celeste" } };
    expect(linkGame(celeste, [GI, ZZZ], ZZZ)).toEqual({ kind: "other", name: "Celeste" });
  });
  it("falls back to the game on screen when GameBanana didn't say", () => {
    expect(linkGame({ game: null }, [GI, ZZZ], GI)).toEqual({ kind: "game", game: GI });
    expect(linkGame({ game: null }, [], null)).toEqual({ kind: "none" });
  });
});

describe("what a link does", () => {
  const old = file(100, "ellen_maid_v1.zip", 1_700_000_000);
  const blend = file(102, "ellen_maid_blend.7z", 1_700_100_000);
  const newest = file(101, "ellen_maid_v2.zip", 1_700_000_500);
  const m = mod([old, newest, blend]);

  it("opens the page for a link without a file", () => {
    expect(planLink({ modId: 527935 }, m, ZZZ, [])).toEqual({ kind: "page" });
  });
  it("downloads the linked file, even a Blender file the user picked", () => {
    expect(planLink({ modId: 527935, fileId: 101 }, m, ZZZ, [])).toEqual({ kind: "download", file: newest });
    expect(planLink({ modId: 527935, fileId: 102 }, m, ZZZ, [])).toEqual({ kind: "download", file: blend });
  });
  it("says so when the file is gone", () => {
    expect(planLink({ modId: 527935, fileId: 999 }, m, ZZZ, [])).toEqual({ kind: "gone" });
  });
  it("asks for the game's Mods folder before downloading", () => {
    expect(planLink({ modId: 527935, fileId: 101 }, m, game("zzz", 19567, null), [])).toEqual({ kind: "setup" });
    expect(planLink({ modId: 527935, fileId: 101 }, m, { ...ZZZ, modsMissing: true }, [])).toEqual({ kind: "setup" });
  });
  it("doesn't install the same file twice", () => {
    const have = entry("a", 101);
    expect(planLink({ modId: 527935, fileId: 101 }, m, ZZZ, [entry("b", 100), have])).toEqual({ kind: "installed", mod: have });
  });
  it("updates the copy in Mods when the link is its newest file", () => {
    const v1 = entry("a", 100, true);
    expect(planLink({ modId: 527935, fileId: 101 }, m, ZZZ, [v1])).toEqual({ kind: "download", file: newest, replaces: v1 });
  });
  it("installs another file of a mod beside the one in Mods", () => {
    expect(planLink({ modId: 527935, fileId: 100 }, m, ZZZ, [entry("a", 101)])).toEqual({ kind: "download", file: old });
    expect(planLink({ modId: 527935, fileId: 101 }, m, ZZZ, [entry("a", 100)])).toEqual({ kind: "download", file: newest });
  });
  it("ignores mods from other sites with the same number", () => {
    const other = { ...entry("x", 101), source: { site: "other", modId: 527935, fileId: 101 } } as unknown as ModEntry;
    expect(planLink({ modId: 527935, fileId: 101 }, m, ZZZ, [other])).toEqual({ kind: "download", file: newest });
  });
});
