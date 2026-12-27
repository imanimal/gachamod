import { describe, expect, it } from "vitest";
import { adultName, adultView, clearFirst, isAdult, noteRatings, unrated, type AdultInfo } from "./adult";

describe("adultView", () => {
  const plain = { nsfw: false, rated: "show" as const };
  const warned = { nsfw: true, rated: "warn" as const };
  const hidden = { nsfw: true, rated: "hide" as const };

  it("leaves unrated mods alone whatever the switch says", () => {
    expect(adultView(plain, "hide", {})).toBe("show");
  });

  it("follows the main switch for ratings for adults", () => {
    expect(adultView(warned, "hide", {})).toBe("hide");
    expect(adultView(warned, "blur", {})).toBe("blur");
    expect(adultView(hidden, "show", {})).toBe("show");
  });

  it("shows a mod rated only for things that aren't about adults", () => {
    expect(adultView({ nsfw: true, rated: "show" }, "hide", {})).toBe("show");
    expect(adultView({ nsfw: true, rated: "show" }, "hide", { bg: "hide" })).toBe("hide");
  });

  it("takes the strictest rating a mod could have until its ratings are known", () => {
    // skimpy attire shown, nudity hidden: a "warn" mod can't have nudity, a "hide" one could
    const choices = { sa: "show", lp: "show", st: "show", sc: "show" } as const;
    expect(adultView(warned, "hide", choices)).toBe("show");
    expect(adultView(hidden, "hide", choices)).toBe("hide");
  });

  it("goes by a mod's own ratings once they're known", () => {
    noteRatings(901, ["sa"]);
    expect(adultView({ id: 901, ...hidden }, "hide", { sa: "show" })).toBe("show");
    expect(adultView({ nsfw: true, rated: "hide", ratings: ["nu"] }, "show", { nu: "blur" })).toBe("blur");
  });

  it("puts the mods somebody can see before the blurred ones and leaves none out", () => {
    const list = [{ id: 1, ...hidden }, { id: 2, ...plain }, { id: 3, ...warned }, { id: 4, ...plain }];
    const ids = (main: "blur" | "show") => clearFirst(list, (m: AdultInfo) => adultView(m, main, {}, [])).map((m) => m.id);
    expect(ids("blur")).toEqual([2, 4, 1, 3]);
    expect(ids("show")).toEqual([1, 2, 3, 4]);
  });

  it("counts adult words in a name GameBanana didn't mark", () => {
    expect(adultView({ name: "Ellen (Nude)", ...plain }, "hide", {})).toBe("hide");
    expect(adultView({ name: "Ellen casual outfit", ...plain }, "hide", {})).toBe("show");
  });

  it("follows the player's own mark on a mod GameBanana has no rating for", () => {
    noteRatings(902, []);
    noteRatings(903, ["bg"]);
    expect(adultView({ id: 902, nsfw: true }, "hide", {})).toBe("hide");
    expect(adultView({ id: 902, nsfw: false }, "hide", {})).toBe("show");
    expect(adultView({ id: 903, nsfw: true }, "hide", {})).toBe("show");
  });

  it("keeps mods from a list that can't say out only where rated ones would be", () => {
    expect(adultView({ nsfw: false, unsure: true }, "hide", {})).toBe("hide");
    expect(adultView({ nsfw: false, unsure: true }, "blur", {})).toBe("show");
  });
});

describe("the player's own mods", () => {
  const mine = { own: "m1", id: 950, name: "Ellen casual outfit", nsfw: false };

  it("hides one nobody rated together with the ones for adults, without opening it first", () => {
    expect(unrated(mine)).toBe(true);
    expect(adultView(mine, "hide", {}, [])).toBe("hide");
    expect(adultView(mine, "blur", {}, [])).toBe("blur");
    expect(adultView(mine, "show", {}, [])).toBe("show");
    // everything shown but nudity: it could be that
    expect(adultView(mine, "show", { nu: "hide" }, [])).toBe("hide");
    // without a page to read too
    expect(adultView({ ...mine, own: "m2", id: null }, "hide", {}, [])).toBe("hide");
  });

  it("goes by the ratings as soon as they're known", () => {
    noteRatings(951, []);
    noteRatings(952, ["nu"]);
    expect(adultView({ ...mine, id: 951 }, "hide", {}, [])).toBe("show");
    expect(adultView({ ...mine, id: 952 }, "show", { nu: "hide" }, [])).toBe("hide");
  });

  it("follows what the player says about one, whatever GameBanana says", () => {
    noteRatings(953, ["nu"]);
    for (const id of [950, 953, null]) expect(adultView({ ...mine, id }, "hide", {}, ["m1"])).toBe("show");
    expect(adultView({ ...mine, nsfw: true, id: null }, "hide", {}, [])).toBe("hide");
  });

  it("isn't called for adults because nobody rated it", () => {
    expect(isAdult(mine)).toBe(false);
    expect(isAdult({ ...mine, name: "Ellen (Nude)" })).toBe(true);
  });

  it("hides whatever could be for adults until the player's choices are read", () => {
    expect(adultView({ ...mine, nsfw: true })).toBe("hide");
  });
});

describe("isAdult", () => {
  it("is about ratings for adults, not violence or alcohol", () => {
    expect(isAdult({ nsfw: true, ratings: ["au", "bg"] })).toBe(false);
    expect(isAdult({ nsfw: true, ratings: ["sa"] })).toBe(true);
    expect(isAdult({ nsfw: true })).toBe(true);
    expect(isAdult({ nsfw: false, name: "Bikini set" })).toBe(true);
  });
});

describe("adultName", () => {
  it("finds the words, not parts of others", () => {
    expect(adultName("Burnice (Nude)")).toBe(true);
    expect(adultName("Nudelholz bakery")).toBe(false);
  });
});
