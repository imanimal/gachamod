// Tests for reading an official outfit from a mod's name (the same cases as outfits.rs, so Browse and the library
// agree), and for looking outfits up.
import { describe, expect, it } from "vitest";
import { USUAL_LOOK, findOutfit, modOutfit, outfitDropPatch, outfitFromName, outfitFromNames, outfitsOf, pickedSkin, skinOf, skinTabsOf, words } from "./outfits";

const id = (game: string, ch: string, name: string) => outfitFromName(game, ch, name)?.id ?? null;

describe("outfits", () => {
  it("splits names like people write them", () => {
    expect(words("JeanSea_Bikini")).toEqual(["jean", "sea", "bikini"]);
    expect(words("Gunnhildr's Legacy")).toEqual(["gunnhildrs", "legacy"]);
    expect(words("AstraChandelier-v2")).toEqual(["astra", "chandelier", "v2"]);
  });

  it("finds an outfit in a name", () => {
    expect(id("gi", "Jean", "Jean Sea Breeze Dandelion Bikini")).toBe("sea-breeze-dandelion");
    expect(id("gi", "Jean", "JeanSea")).toBe("sea-breeze-dandelion");
    expect(id("gi", "Jean", "jeanseabreezedandelion_v2")).toBe("sea-breeze-dandelion");
    expect(id("gi", "Jean", "Gunnhildrs Legacy Recolor")).toBe("gunnhildrs-legacy");
    expect(id("gi", "Keqing", "Opulent Keqing Qipao")).toBe("opulent-splendor");
    expect(id("gi", "Hu Tao", "Hu Tao Cherries Snow Laden Edit")).toBe("cherries-snow-laden");
    expect(id("zzz", "Ellen Joe", "Ellen On Campus Gym")).toBe("on-campus");
    expect(id("zzz", "Luciana de Montefio", "Lucy Princess on Holiday Recolor")).toBe("princess-on-holiday");
    expect(id("zzz", "Aria", "Aria KFC Retexture")).toBe("cuteness-loading");
    expect(id("ww", "Changli", "Changli Laurel Nymph Black")).toBe("laurel-nymph");
    expect(id("ww", "Rover Female", "Perpetual Spark Rover recolor")).toBe("perpetual-spark");
    expect(id("gi", "Jean", "Lisa over Jean Sea Breeze")).toBe("sea-breeze-dandelion");
  });

  it("says nothing when unsure", () => {
    for (const n of ["Jean Bikini", "Jean Summer Dress", "Jean Breeze", "Seaside Jean", "Jean Legacy"]) expect(id("gi", "Jean", n)).toBeNull();
    expect(id("gi", "Lisa", "Lisa Sea Breeze Dandelion")).toBeNull();
    expect(id("gi", "Barbara", "Barbara Summer Bikini")).toBeNull();
    expect(id("zzz", "Belle", "Belle Summer Bikini")).toBeNull();
    expect(id("zzz", "Sunna", "Sunna Maid")).toBeNull();
    expect(id("gi", "Jean", "Sea Breeze Dandelion for default Jean")).toBeNull();
    for (const n of ["Jean (+Sea Breeze) - Bottom Heavy", "Oiled Jean + Sea Breeze Dandelion", "Jean Swimsuit & Sea Breeze", "Hefty Jean |+Sea Breeze|"]) expect(id("gi", "Jean", n), n).toBeNull();
    expect(id("gi", "Jean", "Jean (+Sea Breeze) (Sea Breeze Dandelion)")).toBe("sea-breeze-dandelion");
    expect(id("gi", "Jean", "Jean Sea Breeze & Eye Fix")).toBe("sea-breeze-dandelion");
    expect(id("gi", "Jean", "Jean Sea Breeze to Base")).toBeNull();
    expect(id("gi", "Jean", "Sea Breeze Dandelion over Jean")).toBeNull();
    expect(id("gi", "Jean", "Jean Sea Breeze and Gunnhildr's Legacy pack")).toBeNull();
    expect(outfitFromNames(outfitsOf("gi", "Jean"), ["Jean Sea Breeze", "JeanCN"])).toBeNull();
    expect(id("gi", "Raiden Shogun", "Raiden Sea Breeze")).toBeNull();
    expect(outfitFromName("gi", null, "Jean Sea Breeze")).toBeNull();
  });

  it("looks outfits up", () => {
    expect(outfitsOf("gi", "jean").map((o) => o.id)).toEqual(["sea-breeze-dandelion", "gunnhildrs-legacy"]);
    expect(outfitsOf("gi", "Raiden Shogun")).toEqual([]);
    expect(findOutfit("gi", "Jean", "default")).toBeNull();
    // an id the character doesn't have still names something when another character has it
    expect(findOutfit("gi", "Traveler", "as-heaven-and-earth-are-made-anew")?.name).toBe("As Heaven and Earth Are Made Anew");
    expect(modOutfit({ game: "zzz", character: "Ellen Joe", outfit: "on-campus" })?.name).toBe("On Campus");
    expect(modOutfit({ game: "zzz", character: "Ellen Joe", outfit: null })).toBeNull();
  });

  it("puts each mod under one tab on its character's page", () => {
    const mods = [{ outfit: null }, { outfit: "sea-breeze-dandelion" }, { outfit: USUAL_LOOK }];
    const tabs = skinTabsOf("gi", "Jean", mods);
    expect(tabs.map((o) => o.id)).toEqual(["sea-breeze-dandelion", "gunnhildrs-legacy"]);
    // a mod for the usual look and an outfit has no outfit (outfits.rs), so it is under the usual one
    expect(mods.map((m) => skinOf(m, tabs))).toEqual([USUAL_LOOK, "sea-breeze-dandelion", USUAL_LOOK]);
    // an outfit set under another character's name gets a tab of its own; one nobody has goes under the usual one
    const moved = skinTabsOf("gi", "Jean", [{ outfit: "as-heaven-and-earth-are-made-anew" }]);
    expect(moved.map((o) => o.id)).toEqual(["sea-breeze-dandelion", "gunnhildrs-legacy", "as-heaven-and-earth-are-made-anew"]);
    expect(skinOf({ outfit: "nope" }, tabs)).toBe(USUAL_LOOK);
    // no tabs for a character with only the usual look
    expect(skinTabsOf("gi", "Raiden Shogun", [{ outfit: null }])).toEqual([]);
    expect(pickedSkin(undefined, tabs)).toBe(USUAL_LOOK);
    expect(pickedSkin("gunnhildrs-legacy", tabs)).toBe("gunnhildrs-legacy");
    expect(pickedSkin("nope", tabs)).toBe(USUAL_LOOK);
  });

  it("knows what a drop on an outfit tab changes", () => {
    const found = { character: "Belle", outfit: "summer-skies", outfitSet: false };
    // another tab: that outfit as the user's pick
    expect(outfitDropPatch(found, "belle", "brilliance-of-stars")).toEqual({ outfit: "brilliance-of-stars" });
    expect(outfitDropPatch(found, "Belle", USUAL_LOOK)).toEqual({ outfit: USUAL_LOOK });
    // the tab it is under already, found or picked: nothing to do, so the tab doesn't light up
    expect(outfitDropPatch(found, "Belle", "summer-skies")).toBeNull();
    expect(outfitDropPatch({ character: "Belle", outfit: "summer-skies", outfitSet: true }, "Belle", "summer-skies")).toBeNull();
    expect(outfitDropPatch({ character: "Belle", outfit: null, outfitSet: false }, "Belle", USUAL_LOOK)).toBeNull();
    // someone else's mod moves to the character too
    expect(outfitDropPatch({ character: "Wise", outfit: null, outfitSet: false }, "Belle", "summer-skies")).toEqual({ character: "Belle", outfit: "summer-skies" });
    expect(outfitDropPatch({ character: null, outfit: null, outfitSet: false }, "Belle", USUAL_LOOK)).toEqual({ character: "Belle", outfit: USUAL_LOOK });
  });
});
