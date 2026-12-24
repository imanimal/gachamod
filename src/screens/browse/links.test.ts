// Tests for the links Browse reads from its address field (a mod page's name): every GameBanana shape it opens, and
// what it turns down.
import { describe, expect, it } from "vitest";
import { gbCategoryUrl, gbGameModsUrl, gbMemberUrl, gbModUrl, readBrowseLink } from "./links";

describe("readBrowseLink", () => {
  it("reads mod links in every shape, and a bare mod id", () => {
    const mod = { kind: "mod", id: 527935 };
    expect(readBrowseLink("https://gamebanana.com/mods/527935")).toEqual(mod);
    expect(readBrowseLink("  gamebanana.com/mods/527935/  ")).toEqual(mod);
    expect(readBrowseLink("https://www.gamebanana.com/mods/527935?tab=files#Comments")).toEqual(mod);
    expect(readBrowseLink("https://gamebanana.com/mods/download/527935#FileInfo_1821114")).toEqual(mod);
    expect(readBrowseLink("gachamod:https://gamebanana.com/mmdl/1857996,Mod,527935")).toEqual(mod);
    expect(readBrowseLink("gachamod://mod/527935")).toEqual(mod);
    expect(readBrowseLink("527935")).toEqual(mod);
    expect(readBrowseLink(gbModUrl(527935))).toEqual(mod);
  });

  it("reads fixers, members, a game's mods and categories", () => {
    expect(readBrowseLink("https://gamebanana.com/tools/24821")).toEqual({ kind: "tool", id: 24821 });
    expect(readBrowseLink("https://gamebanana.com/members/1994459")).toEqual({ kind: "member", id: 1994459 });
    expect(readBrowseLink("http://gamebanana.com/members/1994459/submissions")).toEqual({ kind: "member", id: 1994459 });
    expect(readBrowseLink(gbMemberUrl(42))).toEqual({ kind: "member", id: 42 });
    expect(readBrowseLink("https://gamebanana.com/mods/games/8552")).toEqual({ kind: "game", gbId: 8552 });
    expect(readBrowseLink("https://gamebanana.com/games/19567")).toEqual({ kind: "game", gbId: 19567 });
    expect(readBrowseLink(gbGameModsUrl(20357))).toEqual({ kind: "game", gbId: 20357 });
    expect(readBrowseLink("https://gamebanana.com/mods/cats/18140")).toEqual({ kind: "category", id: 18140 });
    expect(readBrowseLink(gbCategoryUrl(30305))).toEqual({ kind: "category", id: 30305 });
  });

  it("turns down anything else", () => {
    for (const bad of ["", "   ", "0", "hello", "https://example.com/mods/123", "https://gamebanana.com/", "https://gamebanana.com/wips/123",
      "https://gamebanana.com/mods/cats/abc", "https://gamebanana.com/dl/1857996", "https://notgamebanana.com/mods/123"]) {
      expect(readBrowseLink(bad)).toBeNull();
    }
  });
});
