import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ModEntry } from "../../lib/api";
import type { Entry } from "../../lib/history";

type Mod = { id: string; name: string; source: { modId: number } | null };
const fake = vi.hoisted(() => ({
  days: 0,
  /** Whether the trash still has the files of mods with no GameBanana link, whatever `days` says. */
  holds: false,
  mods: [] as Mod[],
  trash: [] as Array<{ id: number; modId: string; mod: Mod }>,
  rows: [] as Array<{ id: number; state: string }>,
  toasts: [] as Array<{ text: string; bad: boolean; action?: string }>,
}));

vi.mock("../../lib/api", () => ({
  library: {
    list: async () => fake.mods,
    remove: async (_: string, ids: string[]) => {
      for (const m of fake.mods.filter((x) => ids.includes(x.id))) if (fake.days > 0 || (fake.holds && !m.source)) fake.trash.push({ id: fake.trash.length + 1, modId: m.id, mod: m });
      fake.mods = fake.mods.filter((x) => !ids.includes(x.id));
      return { changed: [], removed: ids, notes: [] };
    },
    trash: async () => fake.trash,
    trashRestore: async (id: number) => {
      const t = fake.trash.find((x) => x.id === id)!;
      fake.trash = fake.trash.filter((x) => x !== t);
      fake.mods.push(t.mod);
      return { changed: [t.mod], removed: [], notes: [] };
    },
  },
  queue: { get: async () => ({ items: fake.rows }), cancel: async (id: number) => { fake.rows.find((r) => r.id === id)!.state = "cancelled"; } },
  errorText: (e: unknown) => (e as Error).message,
}));
vi.mock("../../lib/gamebanana", () => ({
  // mod 404 has no file left, 503 can't be asked right now
  queueLatest: async (_: string, modId: number) => {
    if (modId === 503) throw new Error("GameBanana didn't answer");
    if (modId === 404) return null;
    const row = { id: 100 + fake.rows.length, state: "downloading" };
    fake.rows.push(row);
    return row;
  },
}));
vi.mock("../../lib/store", () => ({ onApp: () => () => {}, noteMods: () => {}, recountMods: () => {} }));
vi.mock("../../lib/scan", () => ({}));
vi.mock("../../lib/elevation", () => ({ sayF10: (n: string[]) => n }));
vi.mock("../../lib/telemetry", () => ({ note: () => {} }));
vi.mock("../../lib/toastGo", () => ({ showDownloads: () => undefined }));
vi.mock("../../ui/toast", () => ({
  toast: (text: string, tone: unknown, action?: { label: string }) => { fake.toasts.push({ text, bad: tone === true, action: action?.label }); return fake.toasts.length; },
  retoast: () => false, dismissToast: () => {},
}));
vi.mock("../settings/automatic", () => ({ trashDaysPref: { get: () => fake.days }, unsourcedPref: { ready: Promise.resolve(), get: () => "ask" } }));
vi.mock("./confirmDelete", () => ({ confirmDelete: async () => true }));

const { entries, redo, undo } = await import("../../lib/history");
const { removeMods } = await import("./data");

const mod = (id: string, modId?: number): Mod => ({ id, name: id, source: modId ? { modId } : null });
const remove = (...ids: string[]) => removeMods("zzz", fake.mods.filter((m) => ids.includes(m.id)) as unknown as ModEntry[]);
const names = () => fake.mods.map((m) => m.id).sort();
const newest = (): Entry => entries()[0]!;

describe("removing mods while the trash keeps no files", () => {
  beforeEach(() => { fake.days = 0; fake.holds = false; fake.trash = []; fake.rows = []; fake.toasts = []; fake.mods = [mod("local"), mod("own"), mod("gb", 7), mod("gone", 404), mod("busy", 503)]; });

  it("offers no Undo for mods that can't come back, and says where the files are", async () => {
    const before = entries().length;
    await remove("local");
    await remove("own");
    expect(entries().length).toBe(before);
    expect(fake.toasts).toEqual([{ text: "Moved the mod to the Recycle Bin", bad: false }, { text: "Moved the mod to the Recycle Bin", bad: false }]);
  });

  it("covers the ones that can come back, and says how many can't", async () => {
    await remove("local", "gb");
    expect(fake.toasts).toEqual([{ text: "Removed 2 mods. Undo can't bring back 1, which isn't on GameBanana", bad: false, action: "Undo" }]);
    expect(newest().brief).toBe("Removed the mod");
  });

  it("brings back a mod whose files the trash still has", async () => {
    fake.holds = true;
    await remove("local");
    expect(fake.toasts[0]!.action).toBe("Undo");
    expect(await undo(newest())).toBe(true);
    expect(names()).toContain("local");
    expect(await redo(newest())).toBe(true);
    expect(names()).not.toContain("local");
  });

  it("downloads a GameBanana mod again on Undo, and Redo stops that or removes the mod it made", async () => {
    await remove("gb");
    expect(await undo(newest())).toBe(true);
    expect(fake.rows.map((r) => r.state)).toEqual(["downloading"]);
    expect(await redo(newest())).toBe(true);
    expect(fake.rows.map((r) => r.state)).toEqual(["cancelled"]);
    expect(await undo(newest())).toBe(true);
    // it's in: the install gives it the id it had
    fake.rows[1]!.state = "done";
    fake.mods.push(mod("gb", 7));
    expect(await redo(newest())).toBe(true);
    expect(names()).not.toContain("gb");
  });

  it("never turns into a Redo when nothing came back", async () => {
    await remove("busy");
    const later = newest();
    expect(await undo(later)).toBe(false);
    // GameBanana may answer later, so it can be tried again
    expect(later.state).toBe("done");
    expect(fake.toasts.at(-1)).toEqual({ text: "Couldn't undo. GameBanana didn't answer", bad: true });

    await remove("gone");
    const never = newest();
    expect(await undo(never)).toBe(false);
    expect(never.state).toBe("gone");
    expect(fake.toasts.at(-1)).toEqual({ text: "Couldn't find a file of gone on GameBanana", bad: true });
  });
});
