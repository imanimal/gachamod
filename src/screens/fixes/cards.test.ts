// The cards of Mods > Problems: one for each mod, which view it's in, its button, and what Fix all and Try all take.
import { describe, expect, it } from "vitest";
import type { ConflictGroup, KeyClash, ModEntry, ModHealthRow, ModProblems, Problem, ProblemFix } from "../../lib/api";
import type { Hold } from "../../lib/holds";
import { sharedNames, similar, buildCards, clashKey, countOf, jobCount, jobsOf, mainOf, notWorking, type Aside, type Card, type Found, type ModCard } from "./cards";
import { filterWords, NO_FILTER, type ProblemFilter } from "./filter";

const fix = (kind: string, ini = "mod.ini"): ProblemFix => ({ kind, ini, from: null, to: null, inis: [] });
const problem = (kind: string, severity: string, f: ProblemFix | null = null, over: Partial<Problem> = {}): Problem => ({ kind, severity, detail: `${kind} in mod.ini`, ini: "mod.ini", fix: f, ...over });
const mod = (id: string, over: Partial<ModEntry> = {}) => ({ id, name: id, enabled: true, character: null, updateAvailable: false, source: { site: "gamebanana", modId: 1 }, ...over }) as unknown as ModEntry;
const lint = (modId: string, ...problems: Problem[]): ModProblems => ({ modId, name: modId, enabled: true, source: null, problems });
const row = (modId: string, over: Partial<ModHealthRow> = {}): ModHealthRow => ({ modId, name: modId, enabled: true, status: "broken", reasons: ["The mod still points to a part from before 2.5, so that part doesn't show (hash)"], since: "2.5", tool: null, swaps: 2, needsAuthor: false, tried: null, reviewed: true, ...over });
const tool = { name: "ZZZ Mod Fixer", url: "https://github.com/x/y" };
const NOTHING: Aside = { holds: {}, file: () => false, clash: () => false };
const never = () => false;

function build(f: Partial<Found> & { list?: ModEntry[] }, aside: Partial<Aside> = {}, filter: ProblemFilter = NO_FILTER, failed: (id: string, p: Problem) => boolean = never) {
  const ids = [...new Set([...(f.lint ?? []).map((m) => m.modId), ...(f.health ?? []).map((r) => r.modId)])];
  const list = [...(f.list ?? []), ...ids.filter((id) => !f.list?.some((m) => m.id === id)).map((id) => mod(id))];
  return buildCards({ mods: new Map(list.map((m) => [m.id, m])), lint: f.lint ?? [], health: f.health ?? [], conflicts: f.conflicts ?? [], clashes: f.clashes ?? [] }, { ...NOTHING, ...aside }, filter, filterWords(filter), failed, (x) => x);
}
const acts = (cards: Card[]) => cards.map((c) => `${c.id} ${c.act}`);

describe("the cards", () => {
  it("are one for each mod, with a count when several things are wrong", () => {
    const { fix: list } = build({ lint: [lint("a", problem("missing_file", "warn", fix("point")), problem("overlap", "bad", fix("keep")), problem("no_key", "info"))], health: [row("a"), row("b"), row("done", { status: "fixed" })] });
    expect(list.map((c) => [c.id, countOf(c)])).toEqual([["m:a", 3], ["m:b", 1]]);
  });

  it("offer the one thing that helps most, and go under No fix when nothing here does", () => {
    const newer = mod("newer", { updateAvailable: true });
    const { fix: list, none } = build({
      list: [newer, mod("loose", { source: null })],
      health: [row("checked"), row("wrong", { swaps: 0, wrong: 2 }), row("newer", { reviewed: false }), row("maybe", { reviewed: false }), row("fixer", { status: "unfixable", tool, reviewed: false }),
        row("tried", { status: "unfixable", tool, reviewed: false, tried: { tool: tool.name, at: 1, changed: 0 } }), row("author", { status: "unfixable", tool, reviewed: false, needsAuthor: true }), row("nobody", { status: "unfixable", reviewed: false })],
      lint: [lint("versions", problem("overlap", "bad", fix("keep"))), lint("library", problem("missing_library", "warn", fix("find"))), lint("empty", problem("bad_ini", "bad")), lint("loose", problem("bad_ini", "bad")),
        lint("texture", problem("missing_file", "warn")), lint("fps", problem("global_trigger", "warn"))],
    });
    expect(acts(list).sort()).toEqual(["m:checked fix", "m:empty download", "m:fixer try", "m:library go", "m:maybe try", "m:newer update", "m:versions choose", "m:wrong back"]);
    expect(acts(none).sort()).toEqual(["m:author wait", "m:fps open", "m:loose open", "m:nobody wait", "m:texture download", "m:tried wait"]);
  });

  it("put mods that are on first, then what shows wrong in game", () => {
    const { fix: list } = build({ list: [mod("off", { enabled: false }), mod("warned"), mod("broken")], health: [row("off"), row("broken", { reviewed: false })], lint: [lint("warned", problem("missing_file", "warn", fix("point")))] });
    expect(list.map((c) => c.id)).toEqual(["m:broken", "m:warned", "m:off"]);
  });

  it("show mods in each other's way as one card with all of them", () => {
    const group = (...ids: string[]): ConflictGroup => ({ mods: ids.map((id) => ({ modId: id, name: id, shared: 1 })), hashes: ["1"], character: "Ellen Joe" });
    const clash = { label: "F6", keys: [{ modId: "a", name: "a", what: "Jacket" }, { modId: "b", name: "b", what: "Hat" }, { modId: "a", name: "a", what: "Shoes" }], others: [] } as unknown as KeyClash;
    const out = build({ conflicts: [group("b", "a"), { ...group("c", "d"), ignored: true }], clashes: [clash] });
    expect(out.fix.map((c) => [c.id, c.type === "mod" ? 0 : c.mods.length])).toEqual([["c:a+b", 2], ["k:a+b", 2]]);
    expect(out.ignored.map((c) => c.id)).toEqual(["c:c+d"]);
    expect(build({ clashes: [clash] }, { clash: (c) => clashKey(c) === "F6|a+b" }).ignored).toHaveLength(1);
  });

  it("name only the mod whose key always works, and end that with one press", () => {
    const key = (modId: string, onScreen: boolean, more = {}) => ({ modId, name: modId, what: "Top", onScreen, ...more });
    const clash = (fix: "check" | "key", keys: unknown[]) => ({ label: "Alt+Up", keys, fix, others: [{ modId: "x", name: "x" }, { modId: "y", name: "y" }] }) as unknown as KeyClash;
    const [one] = build({ list: [mod("a"), mod("x"), mod("y")], clashes: [clash("check", [key("a", false)])] }).fix;
    expect([one!.act, one!.type === "keys" && one!.mods.map((m) => m.modId)]).toEqual(["gate", ["a"]]);
    // mods that can be on screen together: waiting changes nothing, whether they wait already or not. One gets a free key, and
    // where none is free the player gives it one
    for (const onScreen of [true, false]) {
      expect(build({ clashes: [clash("key", [key("a", onScreen, { fixable: true }), key("b", onScreen, { fixable: true, moves: true, to: "ctrl VK_F8" })])] }).fix[0]!.act).toBe("free");
      expect(build({ clashes: [clash("key", [key("a", onScreen, { fixable: true }), key("b", onScreen, { fixable: true, moves: true, to: null })])] }).fix[0]!.act).toBe("choose");
    }
  });

  it("keep what waiting ends apart from what another key ends, also for the same mods and key", () => {
    const clash = (fix: "check" | "key") => ({ label: "J", fix, keys: ["a", "b"].map((modId) => ({ modId, name: modId, what: "Top", onScreen: false, moves: fix === "key" && modId === "b", to: fix === "key" && modId === "b" ? "ctrl VK_F8" : null })), others: [] }) as unknown as KeyClash;
    const both = [clash("key"), clash("check")];
    expect(build({ clashes: both }).fix.map((c) => [c.id, c.act]).sort()).toEqual([["k:a+b", "free"], ["k:a+b|check", "gate"]]);
    expect(new Set(both.map(clashKey)).size).toBe(2);
  });

  it("put every key the same mods share on one card, after everything that is broken", () => {
    const clash = (label: string, ...ids: string[]) => ({ label, keys: ids.map((modId) => ({ modId, name: modId, what: "Top", onScreen: false, fixable: true })), others: [] }) as unknown as KeyClash;
    const f = { list: [mod("off", { enabled: false })], lint: [lint("off", problem("missing_file", "warn", fix("point")))], clashes: [clash("F6", "a", "b"), clash("F7", "b", "a"), clash("F6", "c")] };
    const keys = (cards: Card[]) => cards.map((c) => [c.id, c.type === "keys" ? c.clashes.map((x) => x.label) : []]);
    expect(keys(build(f).fix)).toEqual([["m:off", []], ["k:a+b", ["F6", "F7"]], ["k:c", ["F6"]]]);
    // one key set aside leaves the other
    const half = build(f, { clash: (c) => c.label === "F7" });
    expect([keys(half.fix), keys(half.ignored)]).toEqual([[["m:off", []], ["k:a+b", ["F6"]], ["k:c", ["F6"]]], [["k:a+b", ["F7"]]]]);
  });

  it("say first what only the author can repair, whatever else is wrong with the mod", () => {
    const rabbit = problem("missing_library", "warn", fix("find")), point = problem("missing_file", "warn", fix("point"));
    const { fix: list, none } = build({
      list: [mod("newer", { updateAvailable: true })],
      lint: [lint("remade", rabbit), lint("nobody", point), lint("newer", rabbit), lint("tried", rabbit), lint("both", problem("bad_ini", "bad"), point)],
      health: [row("remade", { status: "unfixable", tool, needsAuthor: true }), row("nobody", { status: "unfixable" }), row("newer", { status: "unfixable", tool, needsAuthor: true }), row("both", { reviewed: false })],
    });
    expect(acts([...list, ...none]).sort()).toEqual(["m:both fix", "m:newer update", "m:nobody wait", "m:remade wait", "m:tried go"]);
    const about = (id: string) => { const p = mainOf([...list, ...none].find((c) => c.id === `m:${id}`) as ModCard); return p?.kind ?? "update"; };
    expect(["remade", "nobody", "newer", "tried", "both"].map(about)).toEqual(["update", "update", "update", "missing_library", "missing_file"]);
  });
  it("offer the download again under To fix for a mod without its body, and for a texture under No fix", () => {
    const { fix: list, none } = build({ list: [mod("tea"), mod("own", { source: null }), mod("shine")], lint: [
      lint("tea", problem("missing_file", "bad"), problem("missing_file", "warn")), lint("own", problem("missing_file", "bad")), lint("shine", problem("missing_file", "warn"))] });
    expect(acts(list)).toEqual(["m:tea download"]);
    // one without a page has nothing to download again: a search by name is no fix
    expect(acts(none).sort()).toEqual(["m:own open", "m:shine download"]);
    expect([...list, ...none].filter((c) => c.type === "mod" && notWorking(c)).map((c) => c.id).sort()).toEqual(["m:own", "m:tea"]);
  });

  it("know which mods don't work in the game, not the ones with only a hint", () => {
    const { fix: list, none } = build({ health: [row("old"), row("small", { status: "partly" })], lint: [lint("empty", problem("bad_ini", "bad")), lint("texture", problem("missing_file", "warn"))] });
    expect([...list, ...none].filter((c) => c.type === "mod" && notWorking(c)).map((c) => c.id).sort()).toEqual(["m:empty", "m:old"]);
  });

  it("go aside together only with cards that have nothing else wrong", () => {
    const orfix = problem("orfix", "warn"), gone = problem("missing_file", "bad", fix("point"));
    const { fix: a, none: b } = build({ list: ["one", "two", "both"].map((id) => mod(id)), lint: [lint("one", orfix), lint("two", orfix), lint("both", orfix, gone)] });
    const all = [...a, ...b], of = (id: string) => similar(all.find((c) => c.id === `m:${id}`)!, all).map((c) => c.id).sort();
    expect(of("one")).toEqual(["m:one", "m:two"]);
    expect(of("both")).toEqual(["m:both", "m:one", "m:two"]);
  });

  it("say what two mods both change by its name", () => {
    const g = { mods: [{ modId: "a", name: "a", shared: 2, parts: ["Hair (0a1b2c3d)", "Hair (5e6f7a8b)", "93c1d2e4"] }], hashes: ["1", "2", "3"], character: null } as unknown as ConflictGroup;
    expect(sharedNames(g)).toEqual(["Hair"]);
  });

  it("move only the part that was set aside to Ignored", () => {
    const point = problem("missing_file", "warn", fix("point")), keep = problem("overlap", "bad", fix("keep"));
    const waits = { kind: "update", at: 1, off: true } as Hold;
    const out = build({ list: [mod("a"), mod("w", { enabled: false })], lint: [lint("a", point, keep)], health: [row("w", { status: "unfixable", needsAuthor: true })] }, { holds: { w: waits }, file: (id, p) => id === "a" && p === point });
    expect(acts(out.fix)).toEqual(["m:a choose"]);
    expect(out.ignored.map((c) => [c.id, countOf(c), c.type === "mod" && !!c.waits])).toEqual([["m:a", 1, false], ["m:w", 1, true]]);
    // "Ignore problems" in a mod's menu sets everything about it aside
    const all = build({ lint: [lint("a", point, keep)], health: [row("a")] }, { holds: { a: { kind: "ignore", at: 1 } } });
    expect([all.fix.length, all.none.length, all.ignored.map(countOf)]).toEqual([0, 0, [3]]);
  });

  it("are narrowed by the kind and the search, down to the problems that match", () => {
    const f = { list: [mod("Maid outfit", { character: "Jane Doe" })], lint: [lint("Maid outfit", problem("overlap", "bad", fix("keep")), problem("missing_orfix", "warn", fix("orfix")))], health: [row("Maid outfit")] };
    const only = (x: Partial<ProblemFilter>) => build(f, {}, { ...NO_FILTER, ...x }).fix.map((c) => [c.act, countOf(c)]);
    expect(only({ kind: "broken" })).toEqual([["choose", 1]]);
    expect(only({ kind: "warnings" })).toEqual([["try", 1]]);
    expect(only({ kind: "update" })).toEqual([["fix", 1]]);
    expect(only({ kind: "keys" })).toEqual([]);
    expect(only({ search: "jane MAID" })).toEqual([["fix", 3]]);
    expect(only({ search: "orfix" })).toEqual([["try", 1]]);
    expect(only({ search: "nothing" })).toEqual([]);
  });
});

describe("Fix all and Try all", () => {
  const point = problem("missing_file", "warn", fix("point")), copies = problem("old_copy", "warn", fix("copies")), orfix = problem("missing_orfix", "warn", fix("orfix")), keep = problem("overlap", "bad", fix("keep"));
  const found = {
    list: [mod("newer", { updateAvailable: true })],
    lint: [lint("both", point, copies, orfix), lint("choice", keep), lint("orfix", orfix), lint("newer", point)],
    health: [row("both"), row("checked"), row("maybe", { reviewed: false }), row("known", { reviewed: false, auto: true }), row("fixer", { status: "unfixable", tool, reviewed: false }), row("author", { status: "unfixable", tool, reviewed: false, needsAuthor: true }), row("newer", { reviewed: false })],
  };
  const jobs = (how: "fix" | "try", leave?: string[], failed = never) => {
    const j = jobsOf(build(found, {}, NO_FILTER, failed).fix, how, failed, new Set(leave));
    return { files: j.files.map((x) => `${x.m.modId} ${x.p.fix!.kind}`).sort(), updates: [...j.updates].sort(), mods: jobCount(j) };
  };

  it("take the checked fixes, and never one nobody checked or one that needs a choice", () => {
    expect(jobs("fix")).toEqual({ files: ["both copies", "both point", "newer point"], updates: ["both", "checked", "known"], mods: 4 });
  });

  it("try only mods with nothing better to press: a newer file, a choice and the author's turn stay the player's", () => {
    expect(jobs("try")).toEqual({ files: ["orfix orfix"], updates: ["fixer", "maybe"], mods: 3 });
  });

  it("leave out mods excluded from automatic fixes", () => {
    expect(jobs("fix", ["both"]).mods).toBe(3);
    expect(jobs("try", ["orfix", "maybe", "fixer"]).mods).toBe(0);
  });

  it("leave out a fix the player said doesn't work here, which only its own card offers again", () => {
    const failed = (id: string, p: Problem) => id === "both" && p.fix?.kind === "point";
    expect(jobs("fix", [], failed as typeof never).files).toEqual(["both copies", "newer point"]);
    const said = build({ health: [row("checked", { failed: true, reviewed: false, auto: false })] });
    expect(acts(said.none)).toEqual(["m:checked again"]);
    expect(jobsOf(said.none, "fix", never).updates).toEqual([]);
    expect(jobsOf(said.none, "again", never).updates).toEqual(["checked"]);
  });

  it("leave out a fix that didn't work for most players, which only its own card makes", () => {
    const votes = (yes: number, no: number) => ({ yes, no, own: false, fails: no > yes });
    // (the backend calls such a fix unreviewed and never automatic)
    const mostly = { health: [row("checked", { votes: votes(41, 4) }), row("fails", { reviewed: false, auto: false, votes: votes(12, 33) })],
      lint: [lint("files", { ...point, votes: votes(4, 9) }, { ...copies, votes: votes(9, 4) }), lint("only", { ...point, votes: votes(4, 9) })] };
    const { fix: list } = build(mostly);
    expect(acts(list).sort()).toEqual(["m:checked fix", "m:fails try", "m:files fix", "m:only try"]);
    const all = (how: "fix" | "try") => { const j = jobsOf(list, how, never); return [j.files.map((x) => `${x.m.modId} ${x.p.fix!.kind}`), j.updates]; };
    expect(all("fix")).toEqual([["files copies"], ["checked"]]);
    expect(all("try")).toEqual([[], []]);
    const own = (id: string) => jobsOf(list.filter((c) => c.id === id), "try", never);
    expect([own("m:fails").updates, own("m:only").files.length]).toEqual([["fails"], 1]);
  });

  it("have nothing to do with conflicts and shared keys", () => {
    const pair = build({ conflicts: [{ mods: [{ modId: "a", name: "a", shared: 1 }, { modId: "b", name: "b", shared: 1 }], hashes: ["1"], character: null }] }).fix;
    expect(jobCount(jobsOf(pair, "fix", never)) + jobCount(jobsOf(pair, "try", never))).toBe(0);
    expect((pair[0] as ModCard).view).toBe("fix");
  });
});
