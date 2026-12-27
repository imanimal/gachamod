import { describe, expect, it } from "vitest";
import { breaks } from "./wordBreaks";

describe("a long name", () => {
  it("breaks where a word in it starts", () => {
    expect(breaks("SummerNahida")).toEqual(["Summer", "Nahida"]);
    expect(breaks("RABBITFXBACKUP_ArlecchinoBossMod.ini")).toEqual(["RABBITFXBACKUP_", "Arlecchino", "Boss", "Mod.ini"]);
    expect(breaks("1/Variant.ini")).toEqual(["1/", "Variant.ini"]);
    expect(breaks("The mod SummerNahida")).toEqual(["The mod Summer", "Nahida"]);
  });
  it("stays whole when it is a word", () => { for (const s of ["Nahida", "ORFix", "Jane Doe", "v2", "絶区零", "./x", "Weapon.IB"]) expect(breaks(s)).toEqual([s]); });
  it("isn't broken when it would fit on the next line", () => { expect(breaks("Both change BodyA.Diffuse", 24)).toEqual(["Both change BodyA.Diffuse"]); });
});
