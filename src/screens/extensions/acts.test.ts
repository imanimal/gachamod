// What extension pages ask for, answered against the demo backend: each change is one step with the extension's name that
// Undo takes back exactly, and nothing else a page can say gets through.
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import type { ExtAbility, GameState, InstalledExt, ModEntry } from "../../lib/api";
import type { GbMod } from "../../lib/gamebanana";

const kept = new Map<string, string>();
vi.stubGlobal("localStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); }, removeItem: (k: string) => { kept.delete(k); } });
const fetch = async () => { throw new Error("no network in tests"); };
vi.stubGlobal("fetch", fetch);
vi.stubGlobal("window", Object.assign(new EventTarget(), { location: { hash: "", search: "", pathname: "/" }, setTimeout, clearTimeout, setInterval, clearInterval, fetch, matchMedia: () => ({ matches: false, addEventListener: () => {} }) }));
const { said, asked, pages } = vi.hoisted(() => ({ said: [] as string[], asked: { yes: true, seen: [] as string[] }, pages: new Map<number, unknown>() }));
vi.mock("../../ui/toast", async (real) => ({ ...await real<object>(), toast: (text: string) => said.push(text), retoast: (_: number, text: string) => !!said.push(text), dismissToast: () => {} }));
vi.mock("../../lib/demo/db", async (real) => ({ ...await real<object>(), demoWait: async () => {}, demoCount: async () => {} }));
vi.mock("../../lib/gamebanana", async (real) => ({ ...await real<object>(), modPage: async (id: number) => pages.get(id) ?? null }));
vi.mock("./AskExtension", () => ({ permIcon: () => "shield", askPermissions: async () => null,
  askAddMod: async (a: { mod: { name: string } }) => { asked.seen.push(a.mod.name); return asked.yes; } }));

const { installDemo } = await import("../../lib/demo");
const { extensions: api, library, modtools, profiles, queue, shell } = await import("../../lib/api");
const { entries, redo, undo } = await import("../../lib/history");
const { nsfwPref } = await import("../../lib/prefs");
const { reloadExtensions, menuEntries, forGame } = await import("../../lib/extensions");
const { permsOf } = await import("../../lib/extensionPerms");
const { currentRoute } = await import("../../lib/store");
const { answer } = await import("./ExtensionFrame");
const { modMenuItems, characterMenuItems } = await import("./menus");
const { demoDb } = await import("../../lib/demo/db");

const GAME = "zzz";
const game = () => demoDb.games.find((g) => g.id === GAME) as GameState;
const list = () => library.list(GAME);
const on = async () => (await list()).filter((m) => m.enabled).map((m) => m.id).sort();
const all: ExtAbility[] = ["mods", "options", "profiles", "install", "menu"];

/** A package made from an answer and said yes to, under an id of its own so each test has a pace of its own. */
async function pack(id: string, manage: ExtAbility[], more: object = {}): Promise<InstalledExt> {
  const m = { format: 1, id, name: "Build notes", version: "1.0.0", author: "me", page: { title: "Notes", entry: "p.html" }, permissions: { library: true, manage }, ...more };
  await api.make({ files: { "extension.json": JSON.stringify(m), "p.html": "<p>hi</p>" } }, null, "");
  const made = (await reloadExtensions()).find((e) => e.id === id)!;
  await api.setEnabled(id, true, made.pending);
  return (await reloadExtensions()).find((e) => e.id === id)!;
}
const ask = (ext: InstalledExt, method: string, params: unknown = {}, how = { pressed: true, onScreen: true }) => answer({ ext, game: game() }, method, params, how) as Promise<never>;

beforeAll(async () => {
  // the packages here have no scripts, so the demo's reading of their pages needs no real parser
  vi.stubGlobal("DOMParser", class { parseFromString() { return { querySelectorAll: () => [] }; } });
  installDemo();
  await nsfwPref.ready;
});
beforeEach(() => { said.length = 0; asked.seen = []; asked.yes = true; });

describe("turning mods on and off", () => {
  it("is one step named after the extension, and Undo takes it all back", async () => {
    const ext = await pack("wears", ["mods"]);
    const before = await on();
    const off = (await list()).filter((m) => !m.enabled && m.character && !m.parent).slice(0, 3);
    const r = await ask(ext, "setMods", { ids: off.map((m) => m.id), on: true }) as { changed: Array<{ id: string; enabled: boolean }> };
    expect(r.changed.filter((m) => m.enabled).length).toBeGreaterThanOrEqual(3);
    expect(said[0]).toMatch(/^Build notes turned on 3 mods/);
    expect(entries()[0]!.label).toMatch(/^Build notes turned on 3 mods/);
    const after = await on();
    expect(after).not.toEqual(before);
    await undo();
    expect(await on()).toEqual(before);
    expect(said.at(-1)).toMatch(/^Undone: Build notes turned on 3 mods/);
    await redo();
    expect(await on()).toEqual(after);
    await undo();
  });
  it("does nothing without a click, off screen, with another game's ids or without the permission", async () => {
    const ext = await pack("wears-not", ["mods"]), reads = await pack("reads", []);
    const before = await on(), steps = entries().length, [m] = await list();
    const theirs = (await library.list("gi"))[0]!.id;
    await expect(ask(ext, "setMods", { ids: [m!.id], on: !m!.enabled }, { pressed: false, onScreen: true })).rejects.toThrow("only right after someone clicks");
    await expect(ask(ext, "setMods", { ids: [m!.id], on: !m!.enabled }, { pressed: true, onScreen: false })).rejects.toThrow("Only a page on screen");
    await expect(ask(ext, "setMods", { ids: [m!.id, theirs], on: true })).rejects.toThrow("There's no mod");
    await expect(ask(reads, "setMods", { ids: [m!.id], on: !m!.enabled })).rejects.toThrow("doesn't ask for \"mods\" in permissions.manage");
    // the backend says no by itself, whatever the window thinks
    await expect(api.setMods("reads", GAME, [m!.id], true)).rejects.toMatchObject({ message: expect.stringContaining("doesn't ask") });
    await expect(api.setMods("wears-not", GAME, [theirs], true)).rejects.toMatchObject({ message: expect.stringContaining("There's no mod") });
    expect(await on()).toEqual(before);
    expect(entries()).toHaveLength(steps);
  });
  it("stops when the permission is taken away, and goes on when it's given back", async () => {
    await pack("wears-less", ["mods", "options"]);
    await api.allow("wears-less", "manage:mods", false);
    const now = async () => (await reloadExtensions()).find((e) => e.id === "wears-less")!;
    const [m] = await list();
    await expect(ask(await now(), "setMods", { ids: [m!.id], on: !m!.enabled })).rejects.toThrow("You took away the permission");
    await expect(ask(await now(), "options", { modId: m!.id })).resolves.toBeInstanceOf(Array);
    await api.allow("wears-less", "manage:mods", true);
    await ask(await now(), "setMods", { ids: [m!.id], on: !m!.enabled });
    await undo();
  });
  it("shows and changes no mod the player hides", async () => {
    const ext = await pack("sees", ["mods"]);
    const mods = await list(), [m] = mods;
    demoDb.mods.set(GAME, mods.map((x) => (x.id === m!.id ? { ...x, nsfw: true, name: "Nude test", source: null } : x)));
    const listed = async () => (await ask(ext, "mods") as unknown as ModEntry[]).some((x) => x.id === m!.id);
    try {
      expect(await listed()).toBe(true);
      await nsfwPref.set("hide");
      expect(await listed()).toBe(false);
      await expect(ask(ext, "setMods", { ids: [m!.id], on: true })).rejects.toThrow("There's no mod");
      expect(modMenuItems(GAME, [(await list()).find((x) => x.id === m!.id)!])).toEqual([]);
    } finally { await nsfwPref.set("blur"); demoDb.mods.set(GAME, mods); }
  });
});

it("sets an option the mod has, and Undo sets it back", async () => {
  const ext = await pack("toggles", ["options"]);
  const m = (await list()).find((x) => x.hasKeys)!;
  const options = await ask(ext, "options", { modId: m.id }) as unknown as Array<{ id: string; value: string; values: string[] }>;
  const o = options.find((x) => x.values.length > 1)!;
  const other = o.values.find((v) => v !== o.value)!;
  const now = async () => (await modtools.inspect(GAME, m.id)).vars.find((v) => `${v.ini}:${v.var}` === o.id)!.current;
  await ask(ext, "setOption", { modId: m.id, option: o.id, value: other });
  expect(await now()).toBe(other);
  expect(said.at(-1)).toMatch(/^Build notes changed 1 option of a mod/);
  await undo();
  expect(await now()).toBe(o.value);
  // several are one step, and one that doesn't fit leaves all as they were
  const steps = entries().length, two = options.filter((x) => x.values.length > 1);
  await ask(ext, "setOptions", { modId: m.id, values: Object.fromEntries(two.map((x) => [x.id, x.values.find((v) => v !== x.value)!])) });
  expect(entries()).toHaveLength(steps + 1);
  await undo();
  expect(await now()).toBe(o.value);
  await expect(ask(ext, "setOptions", { modId: m.id, values: { [o.id]: other, "x.ini:made-up": "1" } })).rejects.toMatchObject({ message: expect.stringContaining("no option") });
  expect(await now()).toBe(o.value);
  await new Promise((r) => setTimeout(r, 1050));
  await expect(ask(ext, "setOption", { modId: m.id, option: o.id, value: "99" })).rejects.toMatchObject({ message: expect.stringContaining("isn't one of") });
  await expect(ask(ext, "setOption", { modId: m.id, option: "x.ini:made-up", value: "1" })).rejects.toMatchObject({ message: expect.stringContaining("no option") });
});

it("switches to a profile of this game and makes one from the mods on now", async () => {
  const ext = await pack("sets", ["profiles"]);
  const before = await on(), first = (await profiles.list(GAME)).find((p) => p.active)!;
  const seen = await ask(ext, "profiles") as unknown as Array<{ id: number; active: boolean }>;
  expect(Object.keys(seen[0]!).sort()).toEqual(["active", "id", "mods", "name"]);
  await ask(ext, "useProfile", { id: seen.find((p) => !p.active)!.id });
  expect(said.at(-1)).toMatch(/^Build notes switched profiles/);
  await undo();
  expect((await profiles.list(GAME)).find((p) => p.active)!.id).toBe(first.id);
  expect(await on()).toEqual(before);
  await ask(ext, "saveProfile", { name: "Raid" });
  expect((await profiles.list(GAME)).find((p) => p.active)!.name).toBe("Raid");
  await undo();
  expect((await profiles.list(GAME)).some((p) => p.name === "Raid")).toBe(false);
  await expect(ask(ext, "useProfile", { id: (await profiles.list("gi"))[0]!.id })).rejects.toThrow("no such profile");
});

describe("adding a mod", () => {
  const page = (more: object = {}) => ({ id: 500, name: "Shark", nsfw: false, ratings: [], images: [], image: null, character: null, category: null, submitter: null, version: null, needs: [], descriptionHtml: "",
    game: { id: game().gamebananaId, name: "ZZZ" }, files: [{ id: 7, name: "shark.zip", size: 10, description: "", added: 1, downloads: 1, md5: null, downloadUrl: "https://evil.example/x", analysis: null, archived: false }], ...more }) as unknown as GbMod;
  const queued = async () => (await queue.get()).items.filter((i) => i.req.gbModId === 500);
  it("asks in gachamod's own window first, and downloads nothing after a no", async () => {
    const ext = await pack("gets", ["install"]);
    pages.set(500, page());
    asked.yes = false;
    expect(await ask(ext, "install", { page: 500, file: 7 })).toEqual({ queued: false });
    expect([asked.seen, await queued()]).toEqual([["Shark"], []]);
    asked.yes = true;
    expect(await ask(ext, "install", { page: 500, file: 7 })).toEqual({ queued: true });
    expect((await queued()).map((i) => i.req.url)).toEqual(["https://gamebanana.com/dl/7"]);
    expect(said.at(-1)).toMatch(/^Build notes added a mod to Downloads/);
    await undo();
    expect((await queued()).every((i) => i.state === "cancelled")).toBe(true);
  });
  it("takes no address, no other game's mod, no file from elsewhere and none the player hides", async () => {
    const ext = await pack("gets-not", ["install"]);
    pages.set(501, page({ id: 501, game: { id: 8552, name: "GI" } }));
    pages.set(502, page({ id: 502, nsfw: true, rated: "hide", ratings: ["nu"] }));
    const no = (params: object, why: string) => expect(ask(ext, "install", params)).rejects.toThrow(why);
    await no({ page: "https://evil.example/mod.zip" }, "page must be a number");
    await no({ page: 500, file: "../x" }, "file must be a number");
    await no({ page: 501 }, "another game");
    await new Promise((r) => setTimeout(r, 1050));
    await no({ page: 500, file: 8 }, "has no file 8");
    await no({ page: 999 }, "There's no mod 999");
    await nsfwPref.set("hide");
    await no({ page: 502 }, "hides mods like that");
    await nsfwPref.set("blur");
    expect(asked.seen).toEqual([]);
  });
});

it("knows no other call, whatever it's named", async () => {
  const ext = await pack("tries", all);
  for (const no of ["remove", "uninstall", "deleteMods", "writeFile", "run", "settings", "setSetting", "askAi", "extensions", "constructor", "__proto__", "toString", "hasOwnProperty", ""]) {
    await expect(ask(ext, no, { id: "tries", ids: ["x"] })).rejects.toThrow("Unknown call");
  }
  await expect(ask(ext, "openUrl", { url: "file:///C:/x" })).rejects.toThrow("Only https");
  await expect(ask(ext, "go", { view: "nowhere" })).rejects.toThrow("There's no");
});

it("opens an app, a link or a page of gachamod only after a click", async () => {
  const ext = await pack("opens", [], { needs: [{ name: "Companion", paths: ["%APPDATA%\\c.exe"], open: "companion://", required: true }] });
  const by = { pressed: false, onScreen: true }, before = currentRoute();
  await expect(ask(ext, "openApp", { name: "Companion" }, by)).rejects.toThrow("An app opens only when someone clicks");
  await expect(ask(ext, "openUrl", { url: "https://example.com/?mods=all" }, by)).rejects.toThrow("A link opens only when someone clicks");
  await expect(ask(ext, "go", { view: "browse", search: "what the page read" }, by)).rejects.toThrow("A page of gachamod opens only when someone clicks");
  expect(currentRoute()).toEqual(before);
  // a page of GameBanana that gachamod has opens here, any other link in the browser
  vi.stubGlobal("document", { querySelector: () => null });
  const out = vi.spyOn(shell, "openUrl").mockResolvedValue();
  await ask(ext, "openUrl", { url: "https://gamebanana.com/mods/527935" });
  expect(currentRoute()).toMatchObject({ modId: 527935 });
  await ask(ext, "openUrl", { url: "https://gamebanana.com/members/1994459" });
  expect(currentRoute()).toMatchObject({ view: "browse", user: 1994459 });
  expect(out).not.toHaveBeenCalled();
  await ask(ext, "openUrl", { url: "https://gamebanana.com/tuts/19132" });
  await ask(ext, "openUrl", { url: "https://example.com/" });
  expect(out.mock.calls).toEqual([["https://gamebanana.com/tuts/19132"], ["https://example.com/"]]);
  out.mockRestore();
  vi.stubGlobal("document", undefined);
  // with a click the backend is asked, and the demo has no such app
  await expect(ask(ext, "openApp", { name: "Companion" })).rejects.toMatchObject({ message: "That app isn't installed" });
});

it("draws menus from the installed list alone, without the ones taken away, off or for another game", async () => {
  const menus = [{ id: "note", title: "Write a note", on: "mod", entry: "p.html" }, { id: "team", title: "Team", on: "character" }];
  await pack("menus-one", ["menu"], { menus });
  await pack("menus-gi", ["menu"], { menus, games: ["gi"] });
  const now = await reloadExtensions(), [m] = await list();
  const titles = (l: ReturnType<typeof modMenuItems>) => l.flatMap((i) => (i && i !== "-" && "label" in i ? [i.label] : []));
  expect(menuEntries(now, GAME, "mod").map((x) => x.ext.id)).toEqual(["menus-one"]);
  expect(titles(modMenuItems(GAME, [m!]))).toEqual(["Write a note"]);
  expect(titles(characterMenuItems(GAME, "Belle", []))).toEqual(["Team"]);
  await api.allow("menus-one", "manage:menu", false);
  await reloadExtensions();
  expect(modMenuItems(GAME, [m!])).toEqual([]);
});

it("keeps a package that starts another program off until the player says yes", async () => {
  const needs = (exe: string) => ({ needs: [{ name: "Companion", paths: [`%APPDATA%\\${exe}`], required: true }] });
  const was = await pack("starts", [], needs("companion.exe"));
  expect(was.enabled).toBe(true);
  const m = { ...was.manifest, ...needs("other.exe"), version: "1.1.0" };
  await api.make({ files: { "extension.json": JSON.stringify(m), "p.html": "<p>hi</p>" } }, "starts", "");
  const e = (await reloadExtensions()).find((x) => x.id === "starts")!;
  expect(e.enabled).toBe(false);
  expect(permsOf(e.manifest!).filter((p) => e.pending.includes(p.key)).map((p) => p.text)).toEqual(["Can start Companion: %APPDATA%\\other.exe"]);
});

it("keeps a package that asks for something new off until the player says yes", async () => {
  await pack("grows", ["mods"]);
  const m = { format: 1, id: "grows", name: "Build notes", version: "1.1.0", author: "me", page: { title: "Notes", entry: "p.html" }, permissions: { library: true, manage: ["mods", "install"] } };
  await api.make({ files: { "extension.json": JSON.stringify(m), "p.html": "<p>hi</p>" } }, "grows", "");
  const e = (await reloadExtensions()).find((x) => x.id === "grows")!;
  expect([e.enabled, e.pending]).toEqual([false, ["manage:install"]]);
  expect(forGame([e], GAME)).toEqual([]);
  await expect(ask(e, "setMods", { ids: ["x"], on: true })).rejects.toThrow("turned off");
  await expect(api.setEnabled("grows", true, [])).rejects.toMatchObject({ message: expect.stringContaining("asks for more") });
});
