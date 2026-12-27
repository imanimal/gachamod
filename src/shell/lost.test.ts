// What a lost person types in the search box, asked of the real search: every source the app registers, on the demo's games
// and mods, ranked the way the palette ranks. Enter opens the first one.
import { beforeAll, describe, expect, it, vi } from "vitest";

const page = Object.assign(new EventTarget(), { location: { href: "http://demo/", search: "", hash: "", pathname: "/" }, innerWidth: 1280, innerHeight: 800, matchMedia: () => ({ matches: false, addEventListener() {}, removeEventListener() {} }), setTimeout, clearTimeout, setInterval, clearInterval, fetch: () => Promise.reject(new Error("offline")) });

let ask: (query: string) => Promise<Array<{ id: string; title: string; where?: string }>>;

beforeAll(async () => {
  vi.stubGlobal("window", page);
  vi.stubGlobal("location", page.location);
  vi.stubGlobal("fetch", page.fetch);
  const kept = new Map<string, string>();
  vi.stubGlobal("localStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); }, removeItem: (k: string) => { kept.delete(k); } });
  (await import("../lib/demo")).installDemo();
  for (const f of [import("./commands"), import("./hiddenCommands"), import("../screens/settings/settingsSearch"), import("../screens/library/menus"), import("../lib/reload"),
    import("../screens/profiles/menus"), import("../screens/browse/commands"), import("../screens/home/commands"), import("../screens/settings/Launch"), import("../screens/settings/ModMakers"), import("../screens/settings/Storage")]) await f;
  const { games } = await import("../lib/api");
  const { setGame, setGames } = await import("../lib/store");
  const { commandSources } = await import("../lib/search");
  const { rank } = await import("./CommandPalette");
  setGames(await games.list());
  vi.stubGlobal("document", { querySelector: () => null });
  setGame("zzz");
  ask = async (query) => rank(query, (await Promise.all(commandSources().map(async ([, src]) => src(query)))).flat()).flatMap((g) => g.items);
}, 60_000);

describe("what a lost person types", () => {
  const FIRST: Array<[string, string]> = [
    ["uninstall mod", "how:delete"],
    ["uninstall", "how:delete"],
    ["remove mod", "how:delete"],
    ["delete mod", "how:delete"],
    ["how do i add mods", "how:add"],
    ["install mod", "how:add"],
    ["get skins", "how:add"],
    ["how to use", "how:add"],
    ["skin not showing in game", "how:notshowing"],
    ["mods not showing", "how:notshowing"],
    ["mod not working", "how:notshowing"],
    ["help", "how:notshowing"],
    ["change language", "settings:general"],
    ["turn off mod", "how:toggle"],
    ["update mods", "act:updates"],
    ["fix mods", "page:library:problems"],
    ["where are my mods", "page:library"],
    ["change character skin", "how:skin"],
    ["dark mode", "page:settings:appearance"],
    ["start game", "act:play"],
    ["my mod isn't showing", "how:notshowing"],
    ["mods not working after update", "how:notshowing"],
    ["can't see my mod", "how:notshowing"],
    ["how to remove mods", "how:delete"],
    ["disable mod", "how:toggle"],
    ["how to disable mods", "how:toggle"],
    ["find mods", "how:add"],
    ["skins", "how:add"],
    ["guide", "how:add"],
    ["change outfit", "how:skin"],
    ["game crashes", "page:library:problems"],
    ["mods", "page:library"],
    ["trash", "page:library:archive"],
  ];
  it.each(FIRST)("%s", async (query, id) => {
    const got = await ask(query);
    expect(got[0]?.id, got.slice(0, 6).map((c) => `${c.id} ${c.title}`).join("\n")).toBe(id);
  });

  it("offers the mod that is open first", async () => {
    const { library } = await import("../lib/api");
    const { go } = await import("../lib/store");
    const { removeWords } = await import("../screens/settings/automatic");
    const mod = (await library.list("zzz")).find((m) => m.enabled)!;
    go({ view: "library", modId: mod.id });
    for (const [query, title] of [["uninstall mod", removeWords().label], ["delete mod", removeWords().label], ["turn off mod", "Turn off"]]) {
      const [first] = await ask(query);
      expect([query, first?.title, first?.where]).toEqual([query, title, mod.name]);
    }
  });
});
