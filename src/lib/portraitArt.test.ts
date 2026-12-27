import { describe, expect, it } from "vitest";
import { artOf } from "./portraitArt";
import table from "./portraitArt.json";

describe("large pictures of characters", () => {
  it("asks the wiki's image server for one piece of a file", () => {
    expect(artOf("sp", "Munin")!.big).toMatch(/^https:\/\/static\.wikia\.nocookie\.net\/[\w-]+\/images\/\w\/\w\w\/[^/]+\/revision\/latest\/window-crop\/width\/\d+\/x-offset\/\d+\/y-offset\/\d+\/window-width\/\d+\/window-height\/\d+\?cb=\d+$/);
    expect(artOf("hsr", " caelus ")!.big).toContain("Trailblazer_%28M%29");
  });
  it("has a piece three wide and four tall for everyone in the table, tall enough to be sharp", () => {
    for (const [game, { of }] of Object.entries(table)) for (const [name, row] of Object.entries(of)) {
      const [, , x, y, w, h] = row.split("|").map(Number);
      expect(x >= 0 && y >= 0 && Math.abs(w / h - 0.75) < 0.01 && h >= 290, `${game} ${name} ${row}`).toBe(true);
    }
  });
  it("makes Endfield's addresses itself, for operators nobody listed too", () => {
    expect(artOf("ef", "Chen Qianyu")).toEqual({ big: "https://endfield.wiki.gg/images/Chen_Qianyu_Banner.png", small: "https://endfield.wiki.gg/images/Chen_Qianyu_icon.png" });
    expect(artOf("ef", "Endministrator (F)")!.big).toBe("https://endfield.wiki.gg/images/Endministrator_(Female)_Banner.png");
  });
  it("leaves the other games and unknown names to the lookup", () => {
    expect([artOf("gi", "Amber"), artOf("zzz", "Ellen Joe"), artOf("ww", "Jinhsi"), artOf("sp", "Somebody New")]).toEqual([null, null, null, null]);
  });
});
