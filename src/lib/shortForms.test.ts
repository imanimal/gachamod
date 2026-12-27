import { describe, expect, it } from "vitest";
import { saysAll, spellings, writtenOut } from "./shortForms";
import { modMatches, searchWords } from "../screens/library/data";
import type { ModEntry } from "./api";

describe("short forms in a search", () => {
  it("asks for a short form written out too, before or after the name", () => {
    expect(spellings("Cissia BH", "zzz")).toEqual(["Cissia bottom heavy", "Cissia BH"]);
    expect(spellings("bh cissia")).toEqual(["bottom heavy cissia", "bh cissia"]);
    expect(spellings("s11 bh", "zzz")).toEqual(["soldier 11 bottom heavy", "s11 bh"]);
  });
  it("reads a nickname in its own game only", () => {
    expect(spellings("mc", "ww")).toEqual(["rover", "mc"]);
    expect(spellings("mc", "gi")).toEqual(["traveler", "mc"]);
    expect(spellings("mc", "nte")).toEqual(["zero", "mc"]);
    expect(spellings("mc", "zzz")).toEqual(["mc"]);
    expect(spellings("sw")).toEqual(["sw"]);
  });
  it("leaves words alone that only have the letters in them", () => {
    for (const s of ["abhor", "bhx", "Cissia", "constructor", ""]) expect(spellings(s, "zzz")).toEqual([s]);
    expect(writtenOut("constructor")).toEqual([]);
  });
  it("tells her mods from other characters' of the same kind", () => {
    const ways = spellings("cissia bh");
    expect(saysAll("Bottom Heavy - Clothing Break Cissia", ways)).toBe(true);
    expect(saysAll("CissiaBH v2", ways)).toBe(true);
    expect(saysAll("Bustier Bottom-Heavy Nicole!", ways)).toBe(false);
  });
  it("finds the mod in Mods either way", () => {
    const mod = (name: string, character: string) => ({ name, character, tags: [], source: null, folder: name }) as unknown as ModEntry;
    const all = [mod("Cissia - H Redux (Bottom Heavy | Vanilla)", "Cissia"), mod("CissiaBH v2", "Cissia"), mod("Bunny Venom", "Cissia"), mod("Big boss", "Soldier 11")];
    const hits = (q: string) => all.filter((m) => modMatches(m, searchWords(q))).map((m) => m.name);
    expect(hits("cissia bh")).toEqual(["Cissia - H Redux (Bottom Heavy | Vanilla)", "CissiaBH v2"]);
    expect(hits("s11")).toEqual(["Big boss"]);
  });
});
