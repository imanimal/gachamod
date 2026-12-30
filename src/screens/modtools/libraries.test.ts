// Where a missing library comes from, and what tells the files of one mod apart.
import { describe, expect, it, vi } from "vitest";

vi.mock("./problems", () => ({}));
vi.mock("../browse/versions", () => ({}));
vi.mock("../../ui/kit", () => ({}));
vi.mock("../../ui/toast", () => ({}));
vi.mock("../../lib/api", () => ({}));
vi.mock("../fixes/fixes.css", () => ({}));
const { withXxmi } = await import("./libraries");
const { iniNames } = await import("./PickRows");

describe("a library a mod needs", () => {
  it("comes with XXMI only in the games whose package has it", () => {
    expect([withXxmi("gi", "ORFix"), withXxmi("gi", "TexFX"), withXxmi("zzz", "SlotFix")]).toEqual([true, true, true]);
    expect([withXxmi("zzz", "RabbitFX"), withXxmi("zzz", "ORFix"), withXxmi("zzz", null)]).toEqual([false, false, false]);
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
