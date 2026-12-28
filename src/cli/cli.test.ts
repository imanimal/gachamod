// The command line against the demo backend: what is meant by a name, what needs a yes, and that a change made here can be
// taken back like one made in the window.
// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { No } from "./answer";
import { fits, oneOf } from "./match";
import { TRUST, YES, riskOf } from "./risks";

const kept = new Map<string, string>([["gm.game", "zzz"]]);
vi.stubGlobal("localStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); }, removeItem: (k: string) => { kept.delete(k); } });
// nothing here asks GameBanana
const fetch = async () => { throw new Error("no network in tests"); };
vi.stubGlobal("fetch", fetch);
vi.stubGlobal("window", Object.assign(new EventTarget(), { location: { hash: "", search: "", pathname: "/" }, setTimeout, clearTimeout, setInterval, clearInterval, fetch, matchMedia: () => ({ matches: false, addEventListener: () => {} }) }));
vi.mock("../lib/demo/db", async (real) => ({ ...await real<object>(), demoWait: async () => {}, demoCount: async () => {} }));

const { installDemo } = await import("../lib/demo");
const { library, live, profiles, settings } = await import("../lib/api");
const { refreshGames } = await import("../lib/store");
const { answer, verbs } = await import("./serve");

const run = (verb: string, args: string[] = [], opts: Record<string, unknown> = {}) => answer({ verb, args, opts });
/** Run it and expect it to be done. */
async function ok(verb: string, args: string[] = [], opts: Record<string, unknown> = {}) {
  const r = await run(verb, args, opts);
  if (r.say !== "done") throw new Error(`${verb} ${args.join(" ")}: ${r.text}`);
  return { text: r.text, data: r.data as never as Record<string, never> };
}
const picture = async () => (await library.list("zzz")).map((m) => `${m.id} ${m.name} ${m.enabled} ${m.character}`).sort();
const byName = async (name: string) => (await library.list("zzz")).find((m) => m.name === name)!;

beforeAll(async () => { installDemo(); await refreshGames(); await settings.set("ui.nsfw", "show"); await live.info("zzz"); });

describe("what a name means", () => {
  const list = [{ id: "a1", name: "Ellen Maid" }, { id: "b2", name: "Ellen Maid Summer", more: "Ellen" }, { id: "c3", name: "Shark_Suit-v2", more: "Ellen" }, { id: "d4", name: "艾莲 女仆" }, { id: "e5", name: "Jane" }, { id: "f6", name: "jane" }];
  const of = (x: { id: string; name: string; more?: string }) => x;
  const ids = (asked: string) => fits(list, asked, of).map((x) => x.id);
  it("takes the surest reading", () => {
    expect(ids("b2")).toEqual(["b2"]);
    // the whole name goes before the names it's a part of
    expect(ids("ellen maid")).toEqual(["a1"]);
    expect(ids("summer")).toEqual(["b2"]);
    expect(ids("shark suit")).toEqual(["c3"]);
    expect(ids("maid ellen")).toEqual(["a1", "b2"]);
    expect(ids("女仆")).toEqual(["d4"]);
    expect(ids("shark ellen")).toEqual(["c3"]);
    expect(ids("nobody")).toEqual([]);
    expect(ids("  ")).toEqual([]);
    expect(ids("--")).toEqual([]);
  });
  it("never guesses between two", () => {
    const pick = (asked: string) => oneOf(list, asked, of, { what: "mod", show: (x) => `${x.id} ${x.name}`, where: "Look." });
    expect(pick("Summer").id).toBe("b2");
    // two mods with the very same name
    for (const asked of ["jane", "ellen"]) {
      try { pick(asked); throw new Error("it picked one"); } catch (e) {
        expect(e).toBeInstanceOf(No);
        expect((e as No).why).toBe("several");
        expect((e as No).message).toContain("nothing was changed");
      }
    }
    expect(() => pick("nobody")).toThrow('No mod goes by "nobody". Look.');
  });
});

describe("what needs a yes", () => {
  it("asks for the same things the window does", () => {
    // plain switches in the window
    for (const cmd of ["switcher_set", "pak_loader_set", "code_set", "graphics_set"]) expect(riskOf(cmd, { game: "sp", on: true })).toBe(null);
    // not said, or said in a way the backend may read as on
    for (const a of [{ on: true }, {}, { on: "false" }]) expect(riskOf("extensions_set_enabled", a)?.flag).toBe(TRUST);
    expect(riskOf("extensions_set_enabled", { on: false })).toBe(null);
    expect(riskOf("fixers_allow", { game: "zzz" })?.flag).toBe(TRUST);
    expect(riskOf("code_mine", { game: "sp", id: "x" })?.flag).toBe(TRUST);
    expect(riskOf("mods_remove", {})?.flag).toBe(YES);
    expect(riskOf("library_list", {})).toBe(null);
    for (const cmd of ["cli_say", "overlay_pick", "start_done", "game_launch"]) expect(() => riskOf(cmd, {})).toThrow(No);
  });

  it("changes nothing without it", async () => {
    const before = await picture(), m = await byName("The troubles of a shark");
    const no = await run("mods remove", [m.id]);
    expect(no).toMatchObject({ say: "failed", why: "ask" });
    expect(no.text).toContain("This removes 1 mod from Zenless Zone Zero:");
    expect(no.text).toContain("add --yes");
    expect(no.data).toMatchObject({ wouldRemove: [{ id: m.id, name: m.name }] });
    expect(await picture()).toEqual(before);
    expect((await run("call", ["mods_remove"], { with: { game: "zzz", ids: [m.id] } }))).toMatchObject({ say: "failed", why: "ask" });
    expect(await picture()).toEqual(before);
  });
});

describe("the command line on the demo library", () => {
  beforeEach(async () => { await settings.set("zzz.oneSkin", "auto"); });

  it("has something behind every word", async () => {
    const fs = nodeFs as unknown as { readFileSync(file: URL, encoding: "utf8"): string };
    const args = fs.readFileSync(new URL("../../crates/gachamod-cli/src/args.rs", import.meta.url), "utf8");
    expect([...args.matchAll(/^ {4}c\("([a-z ]+)", \(/gm)].map((m) => m[1]!).sort()).toEqual(verbs().sort());
  });

  it("says where things stand", async () => {
    const s = await ok("status");
    expect(s.text).toContain("On Zenless Zone Zero");
    expect(s.data.current).toBe("zzz");
    const all = await ok("mods list");
    expect((all.data.mods as unknown[]).length).toBe((await library.list("zzz")).length);
    expect((await ok("mods list", ["ellen"])).text).toMatch(/^\d+ of \d+ mods in Zenless Zone Zero/);
  });

  it("turns mods off and on, and takes it back", async () => {
    const m = (await library.list("zzz")).find((x) => x.enabled && !x.parent && x.character)!;
    const before = await picture();
    const off = await ok("mods off", [m.id]);
    expect(off.text).toContain(`Turned off ${m.name}`);
    expect((await byName(m.name)).enabled).toBe(false);
    expect((await ok("mods off", [m.id])).text).toContain("off already");
    expect((await ok("undo")).text).toContain("Took back: Turned off");
    expect(await picture()).toEqual(before);
    expect((await ok("redo")).text).toContain("Made again: Turned off");
    expect((await byName(m.name)).enabled).toBe(false);
    await ok("undo");
    expect(await picture()).toEqual(before);
  });

  it("changes nothing when one of the names fits several", async () => {
    const before = await picture(), sure = (await library.list("zzz")).find((m) => m.enabled)!;
    const no = await run("mods off", [sure.id, "ellen"]);
    expect(no).toMatchObject({ say: "failed", why: "several" });
    expect((no.data as { fits: unknown[] }).fits.length).toBeGreaterThan(1);
    expect(await picture()).toEqual(before);
  });

  it("removes with a yes, and undo brings the mod back", async () => {
    await settings.set("trash.days", "14");
    const before = await picture(), m = await byName("The troubles of a shark");
    const gone = await ok("mods remove", [m.name], { yes: true });
    expect(gone.text).toContain(`Removed ${m.name}`);
    expect(gone.data.removed).toMatchObject([{ id: m.id, undo: true }]);
    expect(await byName(m.name)).toBeUndefined();
    expect((await ok("undo")).text).toContain("Took back: Removed");
    expect(await picture()).toEqual(before);
    // and redo takes it out again
    await ok("redo");
    expect(await byName(m.name)).toBeUndefined();
    await ok("undo");
    expect(await picture()).toEqual(before);
  });

  it("renames, moves, and sets a toggle", async () => {
    const m = (await library.list("zzz")).find((x) => x.hasKeys && x.character)!;
    await ok("mods rename", [m.id, "From the terminal"]);
    expect((await library.get("zzz", m.id)).name).toBe("From the terminal");
    await ok("undo");
    expect((await library.get("zzz", m.id)).name).toBe(m.name);
    const { toggles } = (await ok("toggles list", [m.id])).data as unknown as { toggles: Array<{ toggle: string; values: Array<{ value: string; means: string }>; value: string }> };
    if (toggles.length) {
      const t = toggles[0]!, to = t.values.find((v) => v.value !== t.value)!;
      expect((await ok("toggles set", [m.id, "1", to.means])).data).toMatchObject({ value: to.value, was: t.value });
      expect(await run("toggles set", [m.id, "1", "sideways"])).toMatchObject({ say: "failed", why: "arguments" });
    }
    expect(await run("mods move", [m.id], { to: "Nobody Here" })).toMatchObject({ say: "failed", why: "not_found" });
  });

  it("makes, switches, and deletes profiles", async () => {
    const before = (await profiles.list("zzz")).find((p) => p.active)!;
    await ok("profiles save", ["From a terminal"]);
    expect((await profiles.list("zzz")).find((p) => p.active)?.name).toBe("From a terminal");
    expect((await ok("profiles switch", [before.name])).text).toContain(`Switched to ${before.name}`);
    expect(await run("profiles save", ["From a terminal"])).toMatchObject({ say: "failed", why: "ask" });
    expect(await run("profiles remove", ["From a terminal"])).toMatchObject({ say: "failed", why: "ask" });
    await ok("profiles remove", ["From a terminal"], { yes: true });
    expect((await profiles.list("zzz")).some((p) => p.name === "From a terminal")).toBe(false);
  });

  it("reads and changes settings by plain names", async () => {
    expect((await ok("settings get", ["one-skin"])).data).toMatchObject({ value: "on", game: "zzz" });
    await ok("settings set", ["one-skin", "off"]);
    expect(await settings.get("zzz.oneSkin")).toBe("0");
    await ok("undo");
    expect(await settings.get("zzz.oneSkin")).toBe("auto");
    expect(await run("settings set", ["one-skin", "purple"])).toMatchObject({ say: "failed", why: "arguments" });
    expect((await ok("settings list", ["trash"])).text).toContain("trash-days");
  });

  it("calls the backend by name", async () => {

    expect(((await ok("call", ["library_list"], { with: { game: "zzz" } })).data as unknown as unknown[]).length).toBe((await library.list("zzz")).length);
    expect(await run("call", ["mod_get"], { with: { game: "zzz" } })).toMatchObject({ why: "arguments", text: "mod_get needs id: gachamod-cli call mod_get game=<text> id=<text>" });
    expect(await run("call", ["library_lost"])).toMatchObject({ why: "not_found", text: expect.stringContaining("library_list") as unknown });
    expect(await run("call", ["cli_say"])).toMatchObject({ why: "arguments" });
    const shown = await ok("commands");
    expect(shown.text).toContain("The mods of a game.");
    expect(shown.text).not.toContain("cli_say");
  });

  it("asks before a shorter trash time deletes what is in there", async () => {
    const { trashDaysPref } = await import("../screens/settings/automatic");
    await trashDaysPref.set(30);
    // the demo has removed mods in every game
    for (const old of await library.archive(null)) if (old.trashId !== null) await library.trashPurge(old.trashId);
    const m = await byName("The troubles of a shark");
    await ok("mods remove", [m.id], { yes: true });
    const kept = async () => (await library.trash("zzz")).length, there = await kept();
    expect(there).toBe(1);
    // undo still has the one from just now
    await ok("settings set", ["trash-days", "0"]);
    expect(await kept()).toBe(there);
    const soon = Date.now() + 601_000, now = vi.spyOn(Date, "now").mockImplementation(() => soon);
    await trashDaysPref.set(30);
    // longer, or still long enough for what is in there: nothing goes, so nothing to ask
    await ok("settings set", ["trash-days", "90"]);
    await ok("settings set", ["trash-days", "7"]);
    expect(await kept()).toBe(there);
    const no = await run("settings set", ["trash-days", "0"]);
    expect(no).toMatchObject({ say: "failed", why: "ask", data: { wouldDelete: there } });
    expect(no.text).toContain(`${there} removed mod`);
    expect(no.text).toContain("add --yes");
    expect((await ok("settings get", ["trash-days"])).data).toMatchObject({ value: "7" });
    expect(await kept()).toBe(there);
    await ok("settings set", ["trash-days", "0"], { yes: true });
    expect(await settings.get("trash.days")).toBe("0");
    expect(await kept()).toBe(0);
    // an empty trash has nothing to lose
    await trashDaysPref.set(30);
    await ok("settings set", ["trash-days", "0"]);
    now.mockRestore();
  });

  it("lets call change only harmless settings", async () => {
    const before = await settings.get("trash.days");
    for (const key of ["trash.days", "TRASH.DAYS", " trash.days", "sp.silverium", "nte.anomaly", "nte.loader", "nte.programs", "zzz.reshade", "zzz.launch", "extensions.state", "gi.kickWarn"]) {
      expect(await run("call", ["settings_set"], { with: { key, value: "1" }, yes: true, [TRUST]: true }), key).toMatchObject({ say: "failed", why: "arguments" });
      expect(await settings.get(key), key).toBe(key === "trash.days" ? before : null);
    }
    await ok("call", ["settings_set"], { with: { key: "fun.chill", value: "1" } });
    expect(await settings.get("fun.chill")).toBe("1");
  });

  it("tells about words a command doesn't take", async () => {
    expect(await run("call", ["library_list"], { with: { game: "zzz", on: false } })).toMatchObject({ say: "failed", why: "arguments", text: expect.stringContaining("library_list doesn't take on") as unknown });
  });

  it("answers what goes wrong in words", async () => {
    expect(await run("mods list", [], { game: "nope" })).toMatchObject({ say: "failed", why: "not_found" });
    expect(await run("nope")).toMatchObject({ say: "failed", why: "arguments" });
    // not even a word JavaScript has a meaning for
    expect(await run("constructor")).toMatchObject({ say: "failed", why: "arguments" });
    expect(await run("reload")).toMatchObject({ say: "failed", text: expect.stringContaining("isn't running") as unknown });
  });
});

describe("the yes for what the window asks about", () => {
  const launched: string[] = [];
  beforeAll(async () => {
    await settings.set("trash.days", "14");
    const { games } = await import("../lib/api");
    // a start that fails, so no game counts as starting for the test after it
    vi.spyOn(games, "launch").mockImplementation(async (game, vanilla) => { launched.push(`${game}${vanilla ? " bare" : ""}`); throw new Error("Not in a test"); });
  });
  beforeEach(() => { launched.length = 0; });

  it("play: Genshin with mods, without a question", async () => {
    await run("play", ["gi"]);
    expect(launched).toEqual(["gi"]);
    // the window's own start isn't reachable through call
    expect(await run("call", ["game_launch"], { with: { game: "gi", vanilla: false } })).toMatchObject({ say: "failed", why: "arguments" });
    expect(launched).toEqual(["gi"]);
  });

  it("fix: a program somebody else made", async () => {
    const { fixers } = await import("../lib/api"), ran: number[] = [], allowed: string[] = [];
    const one = vi.spyOn(fixers, "run"), many = vi.spyOn(fixers, "runAll"), yes = vi.spyOn(fixers, "allow");
    const runs = () => one.mock.calls.length + many.mock.calls.length;
    const no = await run("fix", [], { all: true, untested: true });
    expect(no).toMatchObject({ say: "failed", why: "ask", data: { programs: [{ name: "ZZZ Mod Fixer", by: "Vonksdesu" }] } });
    expect(no.text).toContain("ZZZ Mod Fixer by Vonksdesu");
    expect(no.text).toContain(`--${TRUST}`);
    expect([runs(), yes.mock.calls.length, ran, allowed]).toEqual([0, 0, [], []]);
    // --yes is for deleting, not for this
    expect(await run("fix", [], { all: true, untested: true, [YES]: true })).toMatchObject({ say: "failed", why: "ask" });
    expect(runs()).toBe(0);
    await run("fix", [], { all: true, untested: true, [TRUST]: true });
    expect(yes).toHaveBeenCalled();
    expect(runs()).toBeGreaterThan(0);
  });

  it("install: a download with several parts, and somebody's shared mods", async () => {
    const mods = async () => (await library.list("zzz")).length, before = await mods();
    expect(await run("install", ["C:\\Downloads\\friend.gmod"])).toMatchObject({ say: "failed", why: "arguments", text: expect.stringContaining("Open it in gachamod") as unknown });
    await settings.set("downloads.allParts", "0");
    const chance = vi.spyOn(Math, "random").mockReturnValue(0.1);
    try {
      const no = await run("install", ["C:\\Downloads\\Three looks.zip"]);
      expect(no).toMatchObject({ say: "failed", why: "ask" });
      expect(no.text).toContain("has several parts. Pick the ones to install:");
      expect(await mods()).toBe(before);
      const { waiting } = no.data as { waiting: Array<{ download: number; parts: unknown[] }> };
      expect(waiting[0]!.parts.length).toBe(3);
      expect(await run("downloads pick", [String(waiting[0]!.download), "9"])).toMatchObject({ say: "failed", why: "arguments" });
      expect(await mods()).toBe(before);
      expect((await ok("downloads pick", [String(waiting[0]!.download), "1"])).text).toContain("Installed Three looks");
      expect(await mods()).toBe(before + 1);
    } finally { chance.mockRestore(); }
    // the same file once more: nothing goes in, and the answer says so
    vi.spyOn(Math, "random").mockReturnValue(0.9);
    expect((await ok("install", ["C:\\Downloads\\Red hat.zip"])).text).toMatch(/^Installed Red hat/);
    const again = await ok("install", ["C:\\Downloads\\Red hat.zip"]), hat = (await library.list("zzz")).find((m) => m.name === "Red hat")!;
    expect(again.text).toBe(`Red hat is in Mods already, with the same files. --again installs it once more. id: ${hat.id}`);
    expect(again.data).toMatchObject({ installed: [], already: { id: hat.id } });
    expect(await mods()).toBe(before + 2);
    expect((await ok("install", ["C:\\Downloads\\Red hat.zip"], { again: true })).text).toMatch(/^Installed Red hat/);
    expect(await mods()).toBe(before + 3);
    vi.mocked(Math.random).mockRestore();
    // through call neither a file nor a link gets in without these questions
    for (const [cmd, a] of [["install_local", { game: "zzz", paths: ["C:\\x.zip"], choose: [] }], ["queue_add", { req: { game: "zzz", url: "https://example.com/x.zip" } }]] as const) {
      expect(await run("call", [cmd], { with: a }), cmd).toMatchObject({ say: "failed", why: "arguments", text: expect.stringContaining("gachamod-cli install") as unknown });
    }
  }, 30_000);

  it("import: mods that move out of the other manager", async () => {
    const { imm } = await import("../lib/api"), take = vi.spyOn(imm, "takeover");
    const no = await run("import bring", ["imm"], { game: "zzz" });
    expect(no).toMatchObject({ say: "failed", why: "ask" });
    expect(no.text).toContain("Undo can't move them back");
    expect(no.text).toContain("add --yes");
    expect(no.data).toMatchObject({ wouldMove: [{ manager: "imm", game: "zzz", mods: 23 }] });
    expect(await run("import bring", [], { all: true, game: "zzz" })).toMatchObject({ say: "failed", why: "ask" });
    expect(await run("call", ["imm_takeover"], { with: { game: "zzz" } })).toMatchObject({ say: "failed" });
    expect(take).not.toHaveBeenCalled();
    expect((await ok("import bring", ["imm"], { game: "zzz", yes: true })).data).toMatchObject({ mods: 23 });
    expect(take).toHaveBeenCalledTimes(1);
  });
});
