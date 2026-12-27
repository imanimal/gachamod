// Tests for the one-click bring-in's texts and its Undo entry.
import { describe, expect, it, vi } from "vitest";
import { imm, migrate, type GameState, type OtherManager } from "./api";
import { bringInAll, findAll, foundText, onBringInChanged, recordBringIn, resultText, type BroughtIn, type Found } from "./bringIn";

const found = (name: string, kind: Found["kind"], mods: number, presets: number, bytes: number): Found =>
  ({ game: "gi", kind, id: name.toLowerCase(), name, mods, presets, inside: 0, details: 0, bytes, running: false });

describe("bring in everything", () => {
  it("says only managers whose mods are copied keep working", () => {
    const text = foundText([found("JASM", "other", 0, 4, 0), found("GIMM", "other", 22, 0, 3_900_000_000), found("Integrated Mod Manager", "imm", 40, 0, 0)]);
    expect(text).toContain("Copies take");
    expect(text).toContain("GIMM keeps working");
    expect(text).not.toMatch(/JASM[^:]*keep/);
    expect(text).toContain("Mods from Integrated Mod Manager move into Mods.");
    expect(text).toContain("Presets become profiles.");
  });

  it("asks about a game that has no loader yet only when it gets one first", async () => {
    const gimi: OtherManager = { id: "loader-1", name: "Desktop\\GIMI", place: "C:\\Users\\you\\Desktop\\GIMI", library: null, inside: 0, outside: 3, outsideBytes: 9, presets: 0, details: 0, folder: true, running: false, notes: ["n"] };
    const ask = vi.spyOn(migrate, "detect").mockResolvedValue([gimi]);
    const games = [{ id: "gi", xxmi: true, installed: true }, { id: "zzz", xxmi: true, modsDir: "C:\\XXMI\\ZZMI\\Mods" }, { id: "hsr", xxmi: true }] as unknown as GameState[];
    expect((await findAll(games)).map((f) => f.game)).toEqual(["zzz"]);
    const all = await findAll(games, true);
    expect(all.map((f) => [f.game, f.name, f.mods, f.folder, f.notes])).toEqual([["gi", gimi.name, 3, gimi.place, ["n"]], ["zzz", gimi.name, 3, gimi.place, ["n"]]]);
    ask.mockRestore();
  });

  it("counts what came in", () => {
    const text = (mods: number, profiles: number, details = 0) => resultText({ mods, profiles, details });
    expect(text(12, 3)).toBe("Brought in 12 mods and made 3 profiles.");
    expect(text(1, 0)).toBe("Brought in 1 mod.");
    expect(text(0, 2)).toBe("Made 2 profiles.");
    expect(text(0, 0, 4)).toBe("Brought in details for 4 mods.");
    expect(text(0, 0)).toBeNull();
  });

  it("says what a manager only knows", () => {
    const gmm = { ...found("GMM", "other", 0, 0, 0), details: 12 };
    expect(foundText([gmm])).toBe("GMM knows more about 12 mods here: names, characters or links.");
    const text = foundText([gmm, found("JASM", "other", 0, 4, 0)]);
    expect(text).toMatch(/^JASM: 4 presets on this PC\./);
    expect(text).toContain("GMM knows more about 12 mods here");
  });

  it("has no Undo when nothing came in that Undo can take back", () => {
    const r: BroughtIn = { mods: 5, profiles: 0, details: 0, problems: [], open: [], downloads: [], undo: [], moved: [], back: false, games: ["gi"] };
    expect(recordBringIn(r, [])).toBeNull();
  });

  it("keeps the Undo of an import that only changed mods already here", async () => {
    const back = (over: object) => ({ game: "gi", manager: "", placed: [], profiles: [], sidecars: [], turnedOff: [], ...over }) as BroughtIn["undo"][number];
    const undos = [back({ sidecars: [{}] }), back({ turnedOff: ["a"] }), back({ valued: ["b"] }), back({})];
    const run = vi.spyOn(migrate, "import");
    for (const undo of undos) run.mockResolvedValueOnce({ manager: "", added: [], profiles: [], notes: [], downloads: [], undo });
    const r = await bringInAll(undos.map(() => found("JASM", "other", 0, 1, 0)));
    expect(r.undo).toEqual(undos.slice(0, 3));
    run.mockRestore();
  });

  it("goes on where Undo stopped instead of taking a manager's mods back twice", async () => {
    // the library-refresh events go to the window
    vi.stubGlobal("window", new EventTarget());
    const back = (game: string) => ({ game }) as unknown as BroughtIn["undo"][number];
    const undo = vi.spyOn(migrate, "undo").mockResolvedValueOnce([]).mockRejectedValueOnce(new Error("Close the game first")).mockResolvedValue([]);
    const e = recordBringIn({ mods: 3, profiles: 0, details: 0, problems: [], open: [], downloads: [], undo: [back("gi"), back("hsr")], moved: [], back: true, games: ["gi", "hsr"] }, [])!;
    await expect(e.undo()).rejects.toThrow("Close the game first");
    await e.undo();
    expect(undo.mock.calls.map(([u]) => u.game)).toEqual(["gi", "hsr", "hsr"]);
    vi.unstubAllGlobals();
  });

  it("knows what moved and stays, and calls an Undo of settings alone that", async () => {
    vi.stubGlobal("window", new EventTarget());
    const zoom = { what: "zoom", key: null } as never;
    const moves = { ...found("Integrated Mod Manager", "imm", 24, 0, 0), settings: [zoom] };
    const take = vi.spyOn(imm, "takeover").mockResolvedValue({ added: ["a", "b"], profiles: ["Daily"], notes: [] } as never);
    const run = vi.spyOn(migrate, "import").mockResolvedValue({ manager: "", added: [], profiles: [], notes: [], downloads: [], settings: [zoom], undo: { game: "gi", sidecars: [], turnedOff: [] } } as never);
    const r = await bringInAll([moves]);
    expect([r.mods, r.moved, r.back, r.undo.length]).toEqual([2, ["Integrated Mod Manager"], false, 1]);
    const e = recordBringIn(r, [moves])!;
    expect(e.label).toBe("Brought in the settings from Integrated Mod Manager");
    // Redo brings the settings in again, and never moves the mods a second time
    vi.spyOn(migrate, "undo").mockResolvedValue([]);
    await e.undo();
    await e.redo();
    expect([take.mock.calls.length, run.mock.calls.length]).toEqual([1, 2]);
    // with another manager's copies beside it, Undo has mods to take back
    run.mockResolvedValue({ manager: "", added: ["c"], profiles: [], notes: [], downloads: [], undo: { game: "gi", sidecars: [], turnedOff: [] } } as never);
    expect((await bringInAll([{ ...moves, settings: [] }, found("JASM", "other", 1, 0, 9)])).back).toBe(true);
    run.mockRestore(); take.mockRestore();
    vi.unstubAllGlobals();
  });

  it("tells the page that offers it to look again after Undo and after Redo", async () => {
    vi.stubGlobal("window", new EventTarget());
    vi.spyOn(migrate, "undo").mockResolvedValue([]);
    const look = vi.fn();
    const off = onBringInChanged(look);
    const e = recordBringIn({ mods: 3, profiles: 0, details: 0, problems: [], open: [], downloads: [], undo: [{ game: "gi" } as unknown as BroughtIn["undo"][number]], moved: [], back: true, games: ["gi"] }, [])!;
    await e.undo();
    expect(look).toHaveBeenCalledTimes(1);
    await e.redo();
    expect(look).toHaveBeenCalledTimes(2);
    off();
    vi.unstubAllGlobals();
  });
});
