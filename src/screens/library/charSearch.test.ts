// Tests for the search over a character's page's list of characters: names, other names and groups.
import { describe, expect, it } from "vitest";
import { placeMatcher, searchNames } from "./charSearch";

const finds = (game: string, query: string, name: string) => placeMatcher(query)!(searchNames(game, name));

describe("character list search", () => {
  it("matches nothing typed as no filter", () => {
    expect(placeMatcher("")).toBeNull();
    expect(placeMatcher("   ")).toBeNull();
  });

  it("finds a character by name, whatever the case, spaces or punctuation", () => {
    expect(finds("zzz", "ellen", "Ellen Joe")).toBe(true);
    expect(finds("zzz", "ellenjoe", "Ellen Joe")).toBe(true);
    expect(finds("zzz", "Ellen-Joe", "Ellen Joe")).toBe(true);
    expect(finds("zzz", "joe ellen", "Ellen Joe")).toBe(true);
    expect(finds("zzz", "miyabi", "Ellen Joe")).toBe(false);
  });

  it("finds every game's main characters by mc", () => {
    const both: Array<[string, string, string]> = [["nte", "Zero (F)", "Zero (M)"], ["sp", "Munin", "Hugin"], ["gi", "Lumine", "Aether"], ["hsr", "Stelle", "Caelus"],
      ["ww", "Rover Female", "Rover Male"], ["zzz", "Belle", "Wise"], ["ef", "Endministrator (F)", "Endministrator (M)"]];
    for (const [game, her, him] of both) {
      for (const q of ["mc", "MC", "main character"]) { expect(finds(game, q, her), `${game} ${q}`).toBe(true); expect(finds(game, q, him), `${game} ${q}`).toBe(true); }
      expect(finds(game, "female mc", her), game).toBe(true);
      expect(finds(game, "female mc", him), game).toBe(false);
    }
    expect(finds("nte", "mc", "Mint")).toBe(false);
  });

  it("finds a character by another name from the game's name list", () => {
    expect(finds("zzz", "rina", "Alexandrina Sebastiane")).toBe(true);
    expect(finds("zzz", "anbi", "Anby Demara")).toBe(true);
    expect(finds("zzz", "丽娜", "Alexandrina Sebastiane")).toBe(true);
    expect(finds("gi", "ei", "Raiden Shogun")).toBe(true);
  });

  it("finds the members of a group by the group's name", () => {
    expect(finds("zzz", "proxy", "Belle")).toBe(true);
    expect(finds("zzz", "proxy", "Wise")).toBe(true);
    expect(finds("zzz", "proxy", "Ellen Joe")).toBe(false);
    expect(finds("gi", "traveler", "Lumine")).toBe(true);
  });

  it("finds a type by its label or its tip", () => {
    const m = placeMatcher("rabbit")!;
    expect(m(["Tools and fixes", "RabbitFX, ORFix and other mods other mods need"])).toBe(true);
    expect(m(["UI", "Menus and the HUD"])).toBe(false);
  });

  it("knows no other names for a game without a list", () => {
    expect(searchNames("pp", "Someone")).toEqual(["Someone"]);
  });
});
