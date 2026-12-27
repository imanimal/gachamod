// The licences list reads THIRD-PARTY-NOTICES.md, so this holds the real file against what is in the app: its npm
// packages, fonts, and sources of fix data. Crates need cargo, so scripts/release.mjs checks those (scripts/notices.mjs).
// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import { describe, expect, it } from "vitest";
import { findNotices, parseNotices } from "./notices";

const fs = nodeFs as unknown as { readFileSync(file: URL, encoding: "utf8"): string; readdirSync(dir: URL): string[] };
const root = new URL("../../../", import.meta.url);
const read = (path: string) => fs.readFileSync(new URL(path, root), "utf8");
const sections = parseNotices(read("THIRD-PARTY-NOTICES.md"));
const names = (title: string) => sections.find((s) => s.title === title)!.entries.map((e) => e.name);
const same = (s: string) => s;

describe("the licences list", () => {
  it("has a licence text for everything in the download but what has none", () => {
    expect(sections.map((s) => s.title)).toEqual(["Fix data", "Fonts", "Icons", "Translator", "Libraries", "Downloaded when used"]);
    const bare = sections.filter((s) => s.title !== "Downloaded when used").flatMap((s) => s.entries).filter((e) => !e.texts.length);
    expect(bare.map((e) => `${e.name}: ${e.licence}`)).toEqual(["EFMI - Version 1.1 Fix: hash numbers only, with credit", "Fix All Character Mods: used with permission", "HSR Fix: used with permission", "SR-Model-Importer-Assets: used with permission", "Xelu's Free Controller & Key Prompts: CC0-1.0", "SQLite: public domain"]);
    expect(sections.flatMap((s) => s.entries).filter((e) => !e.url.startsWith("https://"))).toEqual([]);
  });

  it("names every npm package the app is built from", () => {
    const wanted = Object.keys((JSON.parse(read("package.json")) as { dependencies: Record<string, string> }).dependencies);
    expect(wanted.filter((n) => !names("Libraries").some((e) => e.startsWith(`${n} `)))).toEqual([]);
  });

  it("names every font", () => {
    const files = fs.readdirSync(new URL("src/styles/fonts/", root)).filter((f) => f.endsWith(".woff2"));
    const starts = names("Fonts").map((n) => `${n.toLowerCase().replaceAll(" ", "-")}-`);
    expect(files.filter((f) => !starts.some((s) => f.startsWith(s)))).toEqual([]);
  });

  it("keeps every text of a package that has several", () => {
    const ring = sections.find((s) => s.title === "Libraries")!.entries.find((e) => e.name.startsWith("ring "))!;
    expect(ring.texts.length).toBeGreaterThan(1);
    expect(ring.texts.some((x) => x.includes("Apache License"))).toBe(true);
  });

  it("finds by name, licence, maker, and section", () => {
    const found = (q: string) => findNotices(sections, q, same).flatMap((s) => s.entries.map((e) => e.name));
    expect(found("rubik")).toContain("Rubik");
    expect(found("GPL xxmi")).toContain("XXMI Launcher");
    expect(found("vonksdesu")).toEqual(["ZZZ Mod Fixer"]);
    expect(found("fonts")).toHaveLength(names("Fonts").length);
    expect(found("zzzz nothing")).toEqual([]);
  });
});
