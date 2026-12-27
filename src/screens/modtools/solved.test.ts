import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ModProblems, ProblemFix } from "../../lib/api";

const fake = vi.hoisted(() => ({
  entries: [] as Array<{ label: string; state: string }>,
  broken: new Set<string>(),
  checks: [] as Array<(list: unknown[]) => void>,
  toasts: [] as string[],
}));
vi.mock("../../lib/api", () => ({
  modtools: {
    fix: async (_: string, modId: string, f: { ini: string; inis: string[] }) => { if (fake.broken.has(modId)) throw new Error("in use"); return { id: `${modId}-${f.ini}`, label: `Changed ${f.ini}`, created: f.inis }; },
    lint: () => new Promise((r) => { fake.checks.push(r); }),
  },
  library: {}, errorKind: () => "", errorText: (e: Error) => e.message,
}));
vi.mock("../../lib/gamebanana", () => ({}));
vi.mock("../../lib/holds", () => ({ holdsNow: () => ({}), holdsPref: { get: () => ({}) } }));
vi.mock("../../lib/fixes", () => ({ noteFix: () => {}, healthNow: () => new Map() }));
vi.mock("../library/problemsPlace", () => ({}));
vi.mock("../../lib/history", () => ({ entries: () => fake.entries, toastUndo: (_: unknown, text: string, more?: { label: string }) => fake.toasts.push(more ? `${text} [${more.label}]` : text) }));
vi.mock("../../lib/prefs", () => ({ jsonPref: () => ({ get: () => ({}) }) }));
vi.mock("../../lib/store", () => ({ emitApp: () => {}, go: () => {} }));
vi.mock("../../ui/KeyEditor", () => ({ onKeysChanged: () => {}, recordBackups: (label: string) => { fake.entries.unshift({ label, state: "done" }); } }));
vi.mock("../../ui/toast", () => ({ toast: () => 1, retoast: (_: number, text: string, __: unknown, ___: boolean, more: { label: string } | null) => fake.toasts.push(more ? `${text} [${more.label}]` : text) }));
vi.mock("../../lib/toastGo", () => ({}));
vi.mock("../library/actions", () => ({}));
vi.mock("../browse/findPage", () => ({}));
vi.mock("./toolsBadge", () => ({}));

const { applyFix, lintNow, loadLint, makeFiles } = await import("./problems");
const fix = (ini: string): ProblemFix => ({ kind: "point", ini, from: "a", to: "b", inis: [] });
const mod = (id: string, severity: "bad" | "warn", ...inis: string[]) =>
  ({ modId: id, name: id, enabled: true, problems: inis.map((i) => ({ kind: "missing_file", severity, ini: i, detail: i, fix: fix(i) })) }) as unknown as ModProblems;

describe("A solved problem", () => {
  const step = () => new Promise((r) => { setTimeout(r); });
  const answer = async (list: unknown[]) => { fake.checks.shift()!(list); await step(); };
  const left = () => lintNow("zzz")?.map((m) => `${m.modId}: ${m.problems.map((p) => p.ini).join(" ")}`);
  beforeEach(async () => { fake.entries = []; fake.broken = new Set(); while (fake.checks.length) await answer([]); fake.toasts = []; });

  it("leaves the list at once, before the next check has answered", async () => {
    const list = [mod("a", "bad", "x.ini", "y.ini"), mod("b", "warn", "z.ini")];
    void loadLint("zzz"); await answer(list);
    await applyFix("zzz", list[1]!, list[1]!.problems[0]!.fix!);
    expect(left()).toEqual(["a: x.ini y.ini"]);
    await applyFix("zzz", list[0]!, list[0]!.problems[1]!.fix!);
    expect(left()).toEqual(["a: x.ini"]);
    // one that couldn't be made stays
    fake.broken.add("a");
    await applyFix("zzz", list[0]!, list[0]!.problems[0]!.fix!);
    expect(left()).toEqual(["a: x.ini"]);
  });

  it("says how much is left in the mod, also when only the next check finds it", async () => {
    const list = [mod("a", "bad", "x.ini", "y.ini"), mod("b", "warn", "z.ini")];
    void loadLint("zzz"); await answer(list);
    await applyFix("zzz", list[0]!, list[0]!.problems[0]!.fix!);
    expect(fake.toasts).toEqual(["Fixed 1 of 2 problems in the mod. [See the other one]"]);
    await answer([mod("a", "bad", "y.ini"), list[1]]);
    expect(fake.toasts).toHaveLength(1);
    await applyFix("zzz", list[1]!, list[1]!.problems[0]!.fix!);
    expect(fake.toasts[1]).toBe("Fixed the problem in the mod.");
    await answer([mod("a", "bad", "y.ini"), mod("b", "warn", "new.ini")]);
    expect(fake.toasts[2]).toBe("Fixed 1 of 2 problems in the mod. [See the other one]");
  });

  it("leaves one by one while several are made, and one that fails stays", async () => {
    const list = [mod("a", "bad", "x.ini"), mod("held", "bad", "y.ini"), mod("b", "warn", "z.ini")];
    void loadLint("zzz"); await answer(list);
    fake.broken.add("held");
    const seen: Array<string[] | undefined> = [];
    const made = await makeFiles("zzz", list.map((m) => ({ m, fix: m.problems[0]!.fix! })), () => seen.push(left()));
    expect(seen).toEqual([["a: x.ini", "held: y.ini", "b: z.ini"], ["held: y.ini", "b: z.ini"], ["held: y.ini", "b: z.ini"]]);
    expect(left()).toEqual(["held: y.ini"]);
    expect([made.taken.map((x) => x.backup.id), made.failed]).toEqual([["a-x.ini", "b-z.ini"], 1]);
  });

  it("doesn't come back with a check that began before it, and is checked once more", async () => {
    const list = [mod("a", "bad", "x.ini"), mod("b", "warn", "z.ini")];
    void loadLint("zzz"); await answer(list);
    void loadLint("zzz");
    await applyFix("zzz", list[0]!, list[0]!.problems[0]!.fix!);
    await answer(list);
    expect(left()).toEqual(["b: z.ini"]);
    expect(fake.checks.length).toBe(1);
    await answer([]);
    expect(left()).toEqual([]);
  });
});
