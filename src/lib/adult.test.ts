import { describe, expect, it } from "vitest";
import { adultName, adultView, isAdult, noteRatings } from "./adult";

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

  it("counts adult words in a name GameBanana didn't mark", () => {
    expect(adultView({ name: "Ellen (Nude)", ...plain }, "hide", {})).toBe("hide");
    expect(adultView({ name: "Ellen casual outfit", ...plain }, "hide", {})).toBe("show");
  });

  it("keeps mods from a list that can't say out only where rated ones would be", () => {
    expect(adultView({ nsfw: false, unsure: true }, "hide", {})).toBe("hide");
    expect(adultView({ nsfw: false, unsure: true }, "blur", {})).toBe("show");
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
