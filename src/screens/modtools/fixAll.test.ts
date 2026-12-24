import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ModProblems, ProblemFix } from "../../lib/api";

const fake = vi.hoisted(() => ({
  entries: [] as Array<{ label: string; state: string }>,
  noted: [] as Array<{ modId: string; key: string; label: string; of?: number; entry: unknown }>,
  broken: new Set<string>(),
  excluded: new Set<string>(),
  checks: [] as Array<(list: unknown[]) => void>,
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
vi.mock("../../lib/fixes", () => ({ noteFix: (_: string, modId: string, f: { key: string; label: string; of?: number; entry: unknown }) => { fake.noted.push({ ...f, modId }); } }));
vi.mock("../../lib/history", () => ({ entries: () => fake.entries }));
vi.mock("../../lib/prefs", () => ({ jsonPref: () => ({ get: () => ({}) }) }));
vi.mock("../../lib/store", () => ({ emitApp: () => {}, go: () => {} }));
vi.mock("../../ui/KeyEditor", () => ({ onKeysChanged: () => {}, recordBackups: (label: string) => { fake.entries.unshift({ label, state: "done" }); } }));
vi.mock("../../ui/toast", () => ({ toast: () => 1 }));
vi.mock("../../lib/toastGo", () => ({}));
vi.mock("../library/actions", () => ({}));
vi.mock("../library/noAutoFix", () => ({ excludedMods: async () => fake.excluded }));
vi.mock("./toolsBadge", () => ({}));

const { applyFix, copiesTurnedOff, fixAll, lintNow, loadLint, turnOffCopies } = await import("./problems");
const fix = (ini: string): ProblemFix => ({ kind: "point", ini, from: "a", to: "b", inis: [] });
const mod = (id: string, severity: "bad" | "warn", ...inis: string[]) =>
  ({ modId: id, name: id, enabled: true, problems: inis.map((i) => ({ kind: "missing_file", severity, ini: i, detail: i, fix: fix(i) })) }) as unknown as ModProblems;

describe("Fix all", () => {
  beforeEach(() => { fake.entries = []; fake.noted = []; fake.broken = new Set(); fake.excluded = new Set(); });

  it("leaves each fix it made under Fixed, all with the step's one Undo", async () => {
    fake.broken.add("held");
    fake.excluded.add("left");
    await fixAll("gi", [mod("a", "bad", "x.ini", "y.ini"), mod("held", "bad", "z.ini"), mod("left", "bad", "w.ini"), mod("b", "warn", "v.ini")], {});
    expect(fake.entries.map((e) => e.label)).toEqual(["Fixed 3 problems"]);
    expect(fake.noted.map(({ modId, key, label, of }) => ({ modId, key, label, of }))).toEqual([
      { modId: "a", key: "lint:bad:point:x.ini", label: "Changed x.ini", of: 3 },
      { modId: "a", key: "lint:bad:point:y.ini", label: "Changed y.ini", of: 3 },
      { modId: "b", key: "lint:warn:point:v.ini", label: "Changed v.ini", of: 3 },
    ]);
    expect(new Set(fake.noted.map((f) => f.entry))).toEqual(new Set([fake.entries[0]]));
  });
});

describe("A solved problem", () => {
  const step = () => new Promise((r) => { setTimeout(r); });
  const answer = async (list: unknown[]) => { fake.checks.shift()!(list); await step(); };
  const left = () => lintNow("zzz")?.map((m) => `${m.modId}: ${m.problems.map((p) => p.ini).join(" ")}`);
  beforeEach(async () => { fake.entries = []; fake.noted = []; fake.broken = new Set(); while (fake.checks.length) await answer([]); });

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

describe("Old copies of inis", () => {
  beforeEach(() => { fake.entries = []; fake.noted = []; fake.broken = new Set(); fake.excluded = new Set(); });
  const withCopies = (id: string, ...inis: string[]) =>
    ({ modId: id, name: id, enabled: true, problems: [{ kind: "old_copy", severity: "warn", ini: inis[0], detail: id, fix: { ...fix(inis[0]!), kind: "copies", inis } }] }) as unknown as ModProblems;

  it("go off in every mod with one Undo, and Fix all leaves them alone", async () => {
    fake.broken.add("held");
    const list = [withCopies("a", "BACKUP_x.ini", "RABBITFXBACKUP_x.ini"), withCopies("held", "BACKUP_y.ini"), withCopies("b", "z - Copy.ini")];
    await fixAll("zzz", list, {});
    expect(fake.entries).toEqual([]);
    await turnOffCopies("zzz", list);
    expect(fake.entries.map((e) => e.label)).toEqual(["Turned off 3 old copies"]);
    // one line for all of them, not one under every mod
    expect(fake.noted).toEqual([]);
    expect(copiesTurnedOff("zzz")?.label).toBe("Turned off 3 old copies");
    fake.entries[0]!.state = "undone";
    expect(copiesTurnedOff("zzz")).toBeNull();
  });
});
