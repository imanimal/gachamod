// Tests for the one-click bring-in's texts and its Undo entry.
import { describe, expect, it, vi } from "vitest";
import { migrate } from "./api";
import { bringInAll, foundText, onBringInChanged, recordBringIn, resultText, type BroughtIn, type Found } from "./bringIn";

const found = (name: string, kind: Found["kind"], mods: number, presets: number, bytes: number): Found =>
  ({ game: "gi", kind, id: name.toLowerCase(), name, mods, presets, details: 0, bytes, running: false });

describe("bring in everything", () => {
  it("says only managers whose mods are copied keep working", () => {
    const text = foundText([found("JASM", "other", 0, 4, 0), found("GIMM", "other", 22, 0, 3_900_000_000), found("Integrated Mod Manager", "imm", 40, 0, 0)]);
    expect(text).toContain("Copies take");
    expect(text).toContain("GIMM keeps working");
    expect(text).not.toMatch(/JASM[^:]*keep/);
    expect(text).toContain("Mods from Integrated Mod Manager move into Mods.");
    expect(text).toContain("Presets become profiles.");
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
    const r: BroughtIn = { mods: 5, profiles: 0, details: 0, problems: [], open: [], downloads: [], undo: [], games: ["gi"] };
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
    const e = recordBringIn({ mods: 3, profiles: 0, details: 0, problems: [], open: [], downloads: [], undo: [back("gi"), back("hsr")], games: ["gi", "hsr"] }, [])!;
    await expect(e.undo()).rejects.toThrow("Close the game first");
    await e.undo();
    expect(undo.mock.calls.map(([u]) => u.game)).toEqual(["gi", "hsr", "hsr"]);
    vi.unstubAllGlobals();
  });

  it("tells the page that offers it to look again after Undo and after Redo", async () => {
    vi.stubGlobal("window", new EventTarget());
    vi.spyOn(migrate, "undo").mockResolvedValue([]);
    const look = vi.fn();
    const off = onBringInChanged(look);
    const e = recordBringIn({ mods: 3, profiles: 0, details: 0, problems: [], open: [], downloads: [], undo: [{ game: "gi" } as unknown as BroughtIn["undo"][number]], games: ["gi"] }, [])!;
    await e.undo();
    expect(look).toHaveBeenCalledTimes(1);
    await e.redo();
    expect(look).toHaveBeenCalledTimes(2);
    off();
    vi.unstubAllGlobals();
  });
});
