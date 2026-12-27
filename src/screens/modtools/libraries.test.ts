// Where a missing library comes from, and what tells the files of one mod apart.
import { describe, expect, it, vi } from "vitest";

vi.mock("./problems", () => ({}));
vi.mock("../browse/versions", () => ({}));
vi.mock("../../ui/kit", () => ({}));
vi.mock("../../ui/toast", () => ({}));
vi.mock("../../lib/api", () => ({}));
vi.mock("../fixes/fixes.css", () => ({}));
const { libraryFrom } = await import("./libraries");
const { iniNames } = await import("./PickRows");

describe("a library a mod needs", () => {
  it("has its own page in each game, or comes with XXMI, and is never guessed", () => {
    expect(["zzz", "hsr", "ww", "ef"].map((g) => libraryFrom(g, "RabbitFX"))).toEqual([{ page: 531649 }, { page: 608041 }, { page: 527815 }, { page: 651557 }]);
    expect([libraryFrom("gi", "ORFix"), libraryFrom("gi", "TexFX"), libraryFrom("zzz", "SlotFix")]).toEqual(["xxmi", "xxmi", "xxmi"]);
    expect([libraryFrom("gi", "RabbitFX"), libraryFrom("zzz", "HairFX"), libraryFrom("zzz", null)]).toEqual([null, null, null]);
  });
});

describe("the files to choose one of", () => {
  it("are named by their folders, and by their own name where no folder tells them apart", () => {
    expect(iniNames(["1/Variant.ini", "2/Variant.ini", "3/Variant.ini"])).toEqual(["1", "2", "3"]);
    expect(iniNames(["Merged.ini", "Red\\mod.ini", "Blue/mod.ini"])).toEqual(["Merged", "Red", "Blue"]);
    expect(iniNames(["Outfit/red.ini", "Outfit/blue.ini"])).toEqual(["red", "blue"]);
    expect(iniNames(["a/x.ini", "a/y.ini", "b/z.ini"])).toEqual(["a/x", "a/y", "b"]);
  });
});
