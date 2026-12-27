// Tests for the links Browse reads from its address field (a mod page's name): every GameBanana shape it opens, and
// what it turns down.
import { describe, expect, it, vi } from "vitest";
import { gbCategoryUrl, gbGameModsUrl, gbMemberUrl, gbModUrl, isPaste, linkInSearch, openLink, readBrowseLink } from "./links";
import { registerBrowseCommands } from "./commands";
import { commandSources } from "../../lib/search";
import { shell, type GameState } from "../../lib/api";

const went = vi.hoisted(() => [] as Array<{ modId?: number; toolId?: number; user?: number }>);
vi.mock("../../lib/store", async (real) => ({ ...(await real<object>()), go: (r: object) => { went.push(r); } }));

describe("openLink, a link on a page or in a message", () => {
  it("opens what gachamod shows itself, and the browser for the rest", async () => {
    const out = vi.spyOn(shell, "openUrl").mockResolvedValue();
    openLink("https://gamebanana.com/mods/527935");
    expect(went.pop()?.modId).toBe(527935);
    openLink("https://gamebanana.com/tools/24821");
    expect(went.pop()?.toolId).toBe(24821);
    openLink("https://gamebanana.com/members/1994459");
    expect(went.pop()?.user).toBe(1994459);
    expect(out).not.toHaveBeenCalled();
    // a game gachamod doesn't have, and a tutorial, which it doesn't show
    openLink("https://gamebanana.com/mods/games/1");
    openLink("https://gamebanana.com/tuts/19132");
    await vi.waitFor(() => expect(out.mock.calls.map((c) => c[0])).toEqual(["https://gamebanana.com/tuts/19132", "https://gamebanana.com/mods/games/1"]));
    out.mockRestore();
  });
});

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

  it("a search takes a link for a link and words for words", () => {
    const title = (s: string) => linkInSearch(s)?.title ?? null;
    for (const mod of ["https://gamebanana.com/mods/527935", " gamebanana.com/mods/527935?tab=files ", "https://gamebanana.com/mods/download/527935#FileInfo_1821114",
      "gachamod:https://gamebanana.com/mmdl/1857996,Mod,527935", "gachamod://gb/Mod/527935/https://gamebanana.com/mmdl/1857996", "gachamod://mod/527935"]) expect(title(mod), mod).toBe("Open this mod");
    expect(title("https://gamebanana.com/members/1994459")).toBe("Open this creator");
    expect(title("https://gamebanana.com/tools/24821")).toBe("Open this fixer");
    expect(title("https://gamebanana.com/mods/cats/18140")).toBe("Open this in Browse");
    // a number, a name or a sentence with a link in it is searched for
    for (const words of ["527935", "2b", "ellen joe", "https", "www", "gamebanana", "mod https://gamebanana.com/mods/527935", "gachamod://rdl/1/abc"]) expect(title(words), words).toBeNull();
  });

  it("says what a link is that only a browser can open", () => {
    const away = (s: string) => { const l = linkInSearch(s); return [l?.title, l?.hint]; };
    expect(away("https://gamebanana.com/tuts/19938")).toEqual(["Open in your browser", "Tutorial on GameBanana"]);
    expect(away("https://gamebanana.com/dl/1857996")).toEqual(["Open in your browser", "File on GameBanana"]);
    expect(away("https://gamebanana.com/contests/1")).toEqual(["Open in your browser", "Page on GameBanana"]);
    expect(away("https://mega.nz/file/abc")).toEqual(["Open in your browser", "MEGA"]);
    expect(away("https://www.example.com/x")).toEqual(["Open in your browser", "example.com"]);
  });

  it("tells a pasted text from a typed one", () => {
    expect(isPaste("", "https://gamebanana.com/mods/527935")).toBe(true);
    expect(isPaste("some words", "https://x")).toBe(false);
    expect(isPaste("https://gamebanana.com/mods/1", "https://gamebanana.com/mods/2")).toBe(true);
    expect(isPaste("https://gamebanana.com/mods/5", "https://gamebanana.com/mods/52")).toBe(false);
  });

  it("is one row in the global search, in place of the search for its words", async () => {
    const off = registerBrowseCommands({ id: "zzz", name: "Zenless Zone Zero", short: "ZZZ" } as GameState);
    const rows = async (q: string) => (await Promise.all(commandSources().filter(([id]) => id === "browse-search").map(([, f]) => f(q)))).flat().map((c) => c.title);
    expect(await rows("https://gamebanana.com/mods/527935")).toEqual(["Open this mod"]);
    expect(await rows("ellen")).toEqual(["Search GameBanana for \"ellen\""]);
    off();
  });

  it("turns down anything else", () => {
    for (const bad of ["", "   ", "0", "hello", "https://example.com/mods/123", "https://gamebanana.com/", "https://gamebanana.com/wips/123",
      "https://gamebanana.com/mods/cats/abc", "https://gamebanana.com/dl/1857996", "https://notgamebanana.com/mods/123"]) {
      expect(readBrowseLink(bad)).toBeNull();
    }
  });
});
