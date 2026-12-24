import { beforeEach, describe, expect, it, vi } from "vitest";

const fake = vi.hoisted(() => {
  type Row = { id: number; req: { game: string; gbModId: number; localPath?: string }; state: string; modIds?: string[] };
  const s = {
    mods: [] as Array<{ id: string; source: { modId: number } | null; updateAvailable: boolean }>,
    rows: [] as Row[],
    queued: [] as Array<{ game: string; modId: number; replaces?: string }>,
    toasts: [] as string[],
    quiet: [] as number[],
    nothingNew: [] as string[],
    fetched: [] as number[],
    outs: [] as string[][],
    outFails: false,
    notes: [] as string[],
    onChange: null as null | ((snap: { items: Row[] }) => void),
  };
  return s;
});

vi.mock("./api", () => ({
  library: { list: async () => fake.mods },
  queue: {
    get: async () => ({ items: fake.rows }),
    onChange: async (cb: (snap: { items: unknown[] }) => void) => { fake.onChange = cb as typeof fake.onChange; return () => {}; },
    onProgress: async () => () => {},
  },
  installs: { local: async (game: string, paths: string[]) => {
    // what's there is queued, and the notes name what isn't, as install_local does
    for (const p of paths.filter((x) => !x.startsWith("gone"))) fake.rows.push({ id: 80 + fake.rows.length, req: { game, gbModId: 0, localPath: p }, state: "waiting" });
    return { notes: fake.notes };
  } },
  drag: {
    onFetch: async () => () => {},
    fetch: async (r: { fileId: number }) => { fake.fetched.push(r.fileId); return `out/${r.fileId}/mod.zip`; },
    out: async (_: string, __: string[], files: string[]) => { fake.outs.push(files); if (fake.outFails) throw new Error("gone"); return true; },
  },
  errorText: (e: unknown) => String(e),
}));
vi.mock("./gamebanana", () => ({
  queueLatest: async (game: string, modId: number, replaces?: string) => {
    fake.queued.push({ game, modId, replaces });
    const row = { id: 50 + fake.queued.length, req: { game, gbModId: modId }, state: "waiting" };
    fake.rows.push(row);
    return row;
  },
  modPage: async (id: number) => ({ id }),
  bestFile: (m: { id: number }) => ({ id: m.id * 10, name: "mod.zip", downloadUrl: "", md5: null, size: 5 }),
}));
vi.mock("../screens/library/afterInstall", () => ({
  quietInstall: (id: number) => { fake.quiet.push(id); },
  noInstallNote: (ids: string[]) => { fake.nothingNew.push(...ids); },
}));
vi.mock("./tauri", () => ({ held: (p: Promise<() => void>) => { void p; return () => {}; } }));
vi.mock("./toastGo", () => ({ showDownloads: () => undefined }));
vi.mock("../ui/toast", () => ({ toast: (text: string) => { fake.toasts.push(text); return 1; }, retoast: () => true, dismissToast: () => {} }));
vi.mock("./notes", () => ({ notesText: (n: string[]) => n.join(". ") }));
vi.mock("./i18n", () => ({
  t: (s: string, v?: Record<string, string | number>) => s.replace(/\{(\w+)\}/g, (_, k: string) => String(v?.[k] ?? `{${k}}`)),
  tn: (n: number, one: string, many: string) => (n === 1 ? one : many).replace("{n}", String(n)),
}));

import { dragOut, fetchArchive, installFiles, installNewest, outReady } from "./gbDrop";

/** Let the queue finish the row `id` with these library ids. */
async function finish(id: number, modIds: string[]) {
  for (let i = 0; i < 20 && !fake.onChange; i++) await new Promise((r) => setTimeout(r, 0));
  const row = fake.rows.find((r) => r.id === id)!;
  row.state = "done";
  row.modIds = modIds;
  fake.onChange!({ items: fake.rows });
}

describe("a Browse mod dropped on a target installs like its card's button", () => {
  beforeEach(() => { fake.mods = []; fake.rows = []; fake.queued = []; fake.toasts = []; fake.quiet = []; fake.nothingNew = []; fake.onChange = null; });

  it("uses an installed copy that is up to date as it is, with no download", async () => {
    fake.mods = [{ id: "a", source: { modId: 7 }, updateAvailable: false }, { id: "b", source: { modId: 9 }, updateAvailable: false }];
    expect(await installNewest("gi", 7)).toEqual(["a"]);
    expect(fake.queued).toEqual([]);
    expect(fake.quiet).toEqual([]);
    // the drop's toast doesn't wait for an install's words
    expect(fake.nothingNew).toEqual(["a"]);
  });

  it("updates an installed copy that has an update, in place", async () => {
    fake.mods = [{ id: "old", source: { modId: 7 }, updateAvailable: true }];
    const done = installNewest("gi", 7);
    await new Promise((r) => setTimeout(r, 0));
    expect(fake.queued).toEqual([{ game: "gi", modId: 7, replaces: "old" }]);
    await finish(51, ["old"]);
    expect(await done).toEqual(["old"]);
    expect(fake.nothingNew).toEqual(["old"]);
    expect(fake.quiet).toEqual([]);
  });

  it("downloads the newest file of a mod that isn't installed and returns what it made", async () => {
    const done = installNewest("gi", 7);
    await new Promise((r) => setTimeout(r, 0));
    expect(fake.queued).toEqual([{ game: "gi", modId: 7, replaces: undefined }]);
    await finish(51, ["n1", "n2"]);
    expect(await done).toEqual(["n1", "n2"]);
    expect(fake.quiet).toEqual([7]);
    expect(fake.nothingNew).toEqual([]);
  });

  it("leaves the install's own toast to a target that only installs", async () => {
    const done = installNewest("gi", 7, true);
    await new Promise((r) => setTimeout(r, 0));
    await finish(51, ["n1"]);
    expect(await done).toEqual(["n1"]);
    expect(fake.quiet).toEqual([]);
  });

  it("follows a download of the mod that is already running instead of queueing it twice", async () => {
    fake.rows = [{ id: 3, req: { game: "gi", gbModId: 7 }, state: "downloading" }];
    const done = installNewest("gi", 7);
    await finish(3, ["x"]);
    expect(await done).toEqual(["x"]);
    expect(fake.queued).toEqual([]);
  });

  it("gives nothing when the download fails or is cancelled", async () => {
    const done = installNewest("gi", 7);
    for (let i = 0; i < 20 && !fake.onChange; i++) await new Promise((r) => setTimeout(r, 0));
    fake.rows[0]!.state = "cancelled";
    fake.onChange!({ items: fake.rows });
    expect(await done).toEqual([]);
  });
});

describe("files from Explorer dropped on a target", () => {
  it("install, and the ones that are gone are named", async () => {
    fake.rows = []; fake.toasts = []; fake.onChange = null;
    fake.notes = ["Installing Maid", '"gone.zip" isn\'t there anymore'];
    const done = installFiles("gi", ["Maid.zip", "gone.zip"]);
    await finish(80, ["n1"]);
    expect(await done).toEqual(["n1"]);
    expect(fake.toasts).toEqual(["Installing 1 mod", '"gone.zip" isn\'t there anymore']);
  });
});

describe("a Browse mod dragged out of the window", () => {
  const p = { kind: "gb" as const, game: "gi", gbModId: 4, name: "x" };
  it("goes out as the archive got once, and gets it again after Windows couldn't take it", async () => {
    await fetchArchive("gi", 4);
    expect(outReady(p)).toBe(true);
    expect(await dragOut(p)).toBe(true);
    expect(fake.fetched).toEqual([40]);
    // the archive is gone a day later
    fake.outFails = true;
    await expect(dragOut(p)).rejects.toThrow("gone");
    expect(outReady(p)).toBe(false);
    fake.outFails = false;
    expect(await dragOut(p)).toBe(true);
    expect(fake.fetched).toEqual([40, 40]);
  });
});
