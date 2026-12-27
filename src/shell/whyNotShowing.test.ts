import { beforeAll, describe, expect, it, vi } from "vitest";
import type { GameState, ModEntry } from "../lib/api";
import type { Card } from "../screens/fixes/cards";
import type { Facts, ModFacts } from "./whyNotShowing";

let why: typeof import("./whyNotShowing");
beforeAll(async () => {
  vi.stubGlobal("window", Object.assign(new EventTarget(), { location: { search: "", hash: "" }, matchMedia: () => ({ matches: false, addEventListener() {} }) }));
  why = await import("./whyNotShowing");
}, 60_000);

const game = (p: Partial<GameState> = {}) => ({ id: "zzz", name: "Zenless Zone Zero", short: "ZZZ", xxmi: true, viaXxmi: true, gameDir: "C:\\Z", installed: true, importerDir: "C:\\X\\ZZMI", modsDir: "C:\\X\\ZZMI\\Mods",
  running: false, reloadKey: "F10", ...p }) as GameState;
const mod = (id: string, p: Partial<ModEntry> = {}) => ({ id, game: "zzz", name: id, enabled: true, character: "Ellen Joe", ...p }) as ModEntry;
const facts = (m: ModEntry, p: Partial<ModFacts> = {}): ModFacts => ({ game: game(), mods: [m], xxmiFolder: null, waits: false, onScreen: null, mod: m, cards: [], aside: false, ...p });
const ofGame = (p: Partial<Facts>) => why.answers(why.OF_THE_GAME, { ...facts(mod("Maid")), ...p }).map((a) => [a.say, a.button?.label]);
const ofMod = (f: ModFacts) => why.answers(why.OF_THE_MOD, f).map((a) => [a.say, a.button?.label]);

describe("the game", () => {
  it("is said once when it can't take mods, with the set-up", () => {
    expect(ofGame({ mods: [], game: game({ modsDir: null, importerDir: null, viaXxmi: false }) })).toEqual([["Zenless Zone Zero isn't set up for mods yet", "Set up ZZZ"]]);
    expect(ofGame({ mods: [] })).toEqual([["No mods are installed for Zenless Zone Zero", "Browse mods"]]);
  });
  it("puts its mods in a folder XXMI Launcher doesn't load", () => {
    const own = game({ viaXxmi: false, importerDir: "D:\\My ZZMI", modsDir: "D:\\My ZZMI\\Mods" });
    expect(ofGame({ game: own, xxmiFolder: "C:\\X\\ZZMI" })).toEqual([["XXMI Launcher loads mods from C:\\X\\ZZMI\\Mods, but gachamod puts them in D:\\My ZZMI\\Mods", "Change the folder"]]);
    expect(ofGame({ game: own, xxmiFolder: "d:/my zzmi/" })).toEqual([]);
    expect(ofGame({ game: own })).toEqual([]);
  });
  it("runs without its mods", () => {
    const runs = (without: string | null, p: Partial<GameState> = {}) => game({ running: true, enabledCount: 1, now: { without, menu: null, menuKnown: true, menuBlocked: false, admin: false } as unknown as GameState["now"], ...p });
    expect(ofGame({ game: runs("outside") })).toEqual([["Zenless Zone Zero runs without your mods, because it wasn't started here", "Restart with mods"]]);
    expect(ofGame({ game: runs("old") }).map((a) => a[1])).toEqual([undefined]);
    expect(ofGame({ game: runs(null) })).toEqual([]);
    expect(ofGame({ game: runs("outside", { running: false }) })).toEqual([]);
  });
});

it("offers the mods that show in the game first, the newest on top, and the ones that only help others last", () => {
  const list = [["RabbitFX", null, 9], ["Cleaner HUD", null, 8], ["Old maid", "Ellen Joe", 1], ["Eous plushie", null, 3], ["New maid", "Ellen Joe", 5]] as const;
  const mods = list.map(([name, character, installedAt]) => mod(name, { character, installedAt, folder: name, group: null, tags: [] }));
  expect(why.toPick(mods).map((m) => m.name)).toEqual(["New maid", "Eous plushie", "Old maid", "RabbitFX", "Cleaner HUD"]);
});

describe("the mod", () => {
  it("is off, and who is on instead", () => {
    const maid = mod("Maid", { enabled: false }), thicc = mod("Thicc"), hud = mod("HUD", { character: null });
    expect(ofMod(facts(maid, { mods: [maid, hud, thicc] }))).toEqual([["Maid is off. Ellen Joe wears Thicc", "Turn it on"]]);
    expect(ofMod(facts(maid, { mods: [maid, hud] }))).toEqual([["Maid is off", "Turn it on"]]);
  });
  it("shares its parts with another one that is on", () => {
    const maid = mod("Maid"), thicc = mod("Thicc"), cards = [{ type: "conflict", mods: [{ modId: "Maid" }, { modId: "Thicc" }] }] as unknown as Card[];
    expect(ofMod(facts(maid, { mods: [maid, thicc], cards }))).toEqual([["Thicc is on too and changes the same parts, so the game shows only one of them", "Turn the other off"]]);
    expect(ofMod(facts(maid, { mods: [maid, { ...thicc, enabled: false }], cards }))).toEqual([]);
  });
  it("has a problem that shows in the game or a file that is gone, never only another warning", () => {
    const card = (severity: string, kind = "x") => [{ type: "mod", view: "fix", act: "open", health: null, lint: { problems: [{ kind, severity, detail: "Body.dds is missing" }] } }] as unknown as Card[];
    expect(ofMod(facts(mod("Maid"), { cards: card("bad") }))).toEqual([["Maid has a problem. Body.dds is missing", "View in Problems"]]);
    expect(ofMod(facts(mod("Maid"), { cards: card("warn") }))).toEqual([]);
    // nothing big, but a file is gone: said by name, never "nothing wrong"
    expect(ofMod(facts(mod("Maid"), { cards: card("warn", "missing_file") }))).toEqual([["Maid has a problem. Body.dds is missing", "View in Problems"]]);
  });
  it("waits for a reload, or for the next start where the game reads mods only then", () => {
    expect(ofMod(facts(mod("Maid"), { waits: true }))).toEqual([["Zenless Zone Zero hasn't loaded your last changes yet. Press F10 in the game", "Load them now"]]);
    expect(ofMod(facts(mod("Maid"), { waits: true, game: game({ id: "sp", name: "Silver Palace", xxmi: false }) }))).toEqual([["Silver Palace reads mods when it starts. Close it and press Play to see your changes", "Close it and play"]]);
  });
  it("is for somebody the game doesn't show now", () => {
    expect(ofMod(facts(mod("Maid"), { onScreen: ["Jane Doe"] }))[0]![0]).toBe("Ellen Joe isn't on screen in the game now. Put them in your team and switch to them");
    for (const onScreen of [null, [], ["ellen joe"]]) expect(ofMod(facts(mod("Maid"), { onScreen }))).toEqual([]);
  });
  it("is fine, and what to do in the game", () => {
    const m = mod("Maid");
    expect(ofMod(facts(m))).toEqual([]);
    expect(why.allFine(facts(m, { game: game({ running: true }) }))).toBe("gachamod finds nothing wrong with Maid. Make sure Ellen Joe wears their usual outfit in the game, then press F10 in the game");
    expect(why.allFine(facts(m))).toBe("gachamod finds nothing wrong with Maid. Start the game with Play here, then look at Ellen Joe in their usual outfit");
    expect(why.allFine(facts(mod("HUD", { character: null }), { game: game({ running: true, id: "sp", reloadKey: "" }) }))).toBe("gachamod finds nothing wrong with HUD. Close the game, press Play, then look again");
  });
});
