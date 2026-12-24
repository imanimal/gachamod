// What an installed mod's picture is under Mods for adults (Preview.tsx), and that no screen draws one past it.
// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import { describe, expect, it } from "vitest";
const { pictureAs, pictureOf } = await import("./Preview");
const { adultView, noteRatings } = await import("../../lib/adult");
const fs = nodeFs as unknown as {
  readdirSync(dir: URL, opts: { recursive: true; encoding: "utf8" }): string[];
  readFileSync(file: URL, encoding: "utf8"): string;
};

const mod = (nsfw: boolean) => ({ name: "Beach Walk", nsfw, source: null, preview: "a.png", thumb: "a.webp" });
const as = (main: "hide" | "blur" | "show") => (m: Parameters<typeof adultView>[0]) => adultView(m, main, {});

describe("an installed mod's picture", () => {
  it("is gone while mods for adults are hidden, blurs with Blur and shows with Show", () => {
    expect(pictureOf(mod(true), as("hide"))).toEqual({ src: null, thumb: null, blur: false });
    expect(pictureOf(mod(true), as("blur"))).toEqual({ src: "a.png", thumb: "a.webp", blur: true });
    expect(pictureOf(mod(true), as("show"))).toEqual({ src: "a.png", thumb: "a.webp", blur: false });
  });
  it("stays for a mod GameBanana has no rating for", () => {
    noteRatings(77, []);
    const rated = { ...mod(false), id: "m1", source: { site: "gamebanana", modId: 77 } as Parameters<typeof pictureOf>[0]["source"] };
    for (const main of ["hide", "blur", "show"] as const) expect(pictureOf(rated, as(main))).toEqual({ src: "a.png", thumb: "a.webp", blur: false });
  });
  it("hides at once for a mod nobody looked up yet", () => {
    expect(pictureOf(mod(false), as("hide"))).toEqual({ src: null, thumb: null, blur: false });
    expect(pictureOf(mod(false), as("show"))).toEqual({ src: "a.png", thumb: "a.webp", blur: false });
  });
  it("looks like that of a mod without one", () => {
    expect(pictureAs("hide", "a.png", "a.webp")).toEqual(pictureAs("hide", null, null));
  });

  // a picture drawn straight from the mod shows a mod for adults while those are hidden
  it("comes from pictureOf or pictureAs on every screen", () => {
    // GameBanana's cards and packs ask adultView themselves; lists to pick a picture from, and the roster's, leave mods
    // for adults out; Storage keeps the paths for later; the in-game tiles take the view (TilePic)
    const others = /screens\/(browse|modtools)\/|LibDialogs|ProfileEditor/;
    const SRC = new URL("../../", import.meta.url);
    const drawn = fs.readdirSync(SRC, { recursive: true, encoding: "utf8" }).map((f) => f.replaceAll("\\", "/")).filter((f) => f.endsWith(".tsx") && !others.test(f) && !f.startsWith("dev/"))
      .flatMap((f) => fs.readFileSync(new URL(f, SRC), "utf8").split("\n").filter((l) => /(src|preview|thumb)[=:] ?\{?(fileUrl\()?\w+\??\.(preview|thumb)\b/.test(l) && !/(wearing|showing)\.thumb|bkKey\(|files: |\bview=\{/.test(l)).map((l) => `${f}: ${l.trim().slice(0, 90)}`));
    expect(drawn).toEqual([]);
  });
});
