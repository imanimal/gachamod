import { describe, expect, it } from "vitest";
import type { ModEntry } from "../../lib/api";
import { characterFolder } from "./folders";

const mod = (relPath: string, character: string | null) => ({ relPath, character, path: `C:\\Mods\\${relPath}` }) as ModEntry;

describe("a character's folder", () => {
  it("is the one with most of their mods, however deep other managers put them", () => {
    const mods = [mod("Ellen Joe/Coat", "Ellen Joe"), mod("Ellen Joe/DISABLED Maid", "Ellen Joe"), mod("character/ellen/a.zip/Ellen", "Ellen Joe"),
      mod("character/dialyn/a.rar/Dialyn 1", "Dialyn"), mod("character/dialyn/b.rar/Dialyn 2", "Dialyn"), mod("Libraries/RabbitFX", null)];
    expect(characterFolder(mods, "ellen joe")).toBe("C:\\Mods\\Ellen Joe");
    expect(characterFolder(mods, "Dialyn")).toBe("C:\\Mods\\character\\dialyn");
  });
  it("falls back to where their first mod lies, and to nothing without one", () => {
    const mods = [mod("Coat", "Ellen Joe"), mod("mix/Maid", "Jane Doe"), mod("mix/Suit", "Nicole Demara")];
    expect(characterFolder(mods, "Ellen Joe")).toBe("C:\\Mods");
    expect(characterFolder(mods, "Jane Doe")).toBe("C:\\Mods\\mix");
    expect(characterFolder(mods, "Miyabi")).toBeNull();
  });
});
