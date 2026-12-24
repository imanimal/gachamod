// Demo handlers for extensions: one repo with the example packages from extensions-repo/ plus a sample that works
// with another app, "Character notes" installed (an older version, so it shows an update), and pages served as one
// HTML string with the bridge inlined and the app's rules for what a page may load. What a page changes goes to the demo
// library through the same demo commands the app's own buttons use. Owner: EXTENSIONS area.
import { call, registerDemo } from "../tauri";
import { permKeys } from "../extensionPerms";
import { checkPackage, inDir, manifestOf } from "./extensionCheck";
import { demoDb } from "./db";
import type { ModEntry, Profile } from "../api/types";
import type { ModInspect } from "../api/modtools";
import type { SwitchReport } from "../api/library";
import type { QueueRequest } from "../api/online";
import { DEFAULT_EXT_SOURCE, type AppStatus, type ExtManifest, type ExtOption, type IndexEntry, type InstalledExt } from "../api/extensions";
import bridge from "../extension-bridge.js?raw";
import notesManifest from "../../../extensions-repo/packages/character-notes/extension.json";
import notesHtml from "../../../extensions-repo/packages/character-notes/notes.html?raw";
import notesJs from "../../../extensions-repo/packages/character-notes/notes.js?raw";
import notesCss from "../../../extensions-repo/packages/character-notes/notes.css?raw";
import notesIcon from "../../../extensions-repo/packages/character-notes/icon.svg?url";
import sakuraManifest from "../../../extensions-repo/packages/sakura-night/extension.json";
import sakuraTheme from "../../../extensions-repo/packages/sakura-night/theme.json";
import sakuraIcon from "../../../extensions-repo/packages/sakura-night/icon.svg?url";
import dayManifest from "../../../extensions-repo/packages/outfit-of-the-day/extension.json";
import dayIcon from "../../../extensions-repo/packages/outfit-of-the-day/icon.svg?url";
const dayFiles = import.meta.glob("../../../extensions-repo/packages/outfit-of-the-day/*.{html,js,css}", { query: "?raw", import: "default", eager: true }) as Record<string, string>;

const sampleHtml = `<!doctype html><html><head><meta charset="utf-8"><style>
main{display:grid;gap:10px;max-width:46rem;padding:2px 2px 12px}p{margin:0;color:var(--text-2)}
button{justify-self:start;padding:8px 14px;border-radius:var(--radius-sm);border:0;background:var(--accent);color:var(--on-accent);cursor:pointer}
</style></head><body><main><p id="t">Looking for the companion app...</p><button id="b" hidden></button></main><script src="build.js"></script></body></html>`;
const sampleJs = `
const t = document.getElementById("t"), b = document.getElementById("b");
async function show(ctx) {
  const [app] = await gachamod.apps();
  if (!app.installed) {
    t.textContent = "Once " + app.name + " is installed, this tab shows " + (ctx.character ? ctx.character.name + "'s" : "your") + " build from it and what to change.";
    b.hidden = true;
  } else {
    t.textContent = app.name + " is installed."; b.textContent = "Open " + app.name; b.hidden = false; b.onclick = () => gachamod.openApp(app.name);
  }
}
if (gachamod.context) show(gachamod.context);
gachamod.on("context", show);
`;

interface Pkg { manifest: ExtManifest; files: Record<string, string>; icon: string | null; themes: unknown[] }
const CATALOG: Record<string, Pkg> = {
  "character-notes": {
    manifest: manifestOf(notesManifest), icon: notesIcon, themes: [],
    files: { "notes.html": notesHtml, "notes.js": notesJs, "notes.css": notesCss },
  },
  "sakura-night": { manifest: manifestOf(sakuraManifest), icon: sakuraIcon, themes: [sakuraTheme], files: {} },
  "outfit-of-the-day": { manifest: manifestOf(dayManifest), icon: dayIcon, themes: [], files: Object.fromEntries(Object.entries(dayFiles).map(([p, text]) => [p.split("/").pop()!, text])) },
  "build-check": {
    manifest: manifestOf({
      id: "build-check", name: "Build check (sample)", version: "0.1.0", author: "gachamod",
      description: "A sample of an extension that works with another app: it adds a Build tab to character pages and asks you to install the companion app first.",
      characterTab: { title: "Build", entry: "build.html" },
      permissions: { library: true, player: false, net: ["http://127.0.0.1:47900"], files: [], manage: [] },
      needs: [{ name: "Companion app", url: "https://example.com", paths: ["%LOCALAPPDATA%\\Programs\\Companion\\companion.exe"], running: "http://127.0.0.1:47900/ping", open: "companion://", required: true }],
    }),
    icon: null, themes: [], files: { "build.html": sampleHtml, "build.js": sampleJs },
  },
};

const kindOf = (m: ExtManifest) => (m.characterTab || m.page || m.menus.length ? "extension" : "theme");
const daysAgo = (d: number) => Math.floor(Date.now() / 1000) - d * 86400;
const entryOf = (p: Pkg, version = p.manifest.version, updated = daysAgo(30)): IndexEntry => ({
  id: p.manifest.id, name: p.manifest.name, version, kind: kindOf(p.manifest),
  author: p.manifest.author, description: p.manifest.description, games: p.manifest.games, homepage: null, icon: p.icon, preview: null,
  download: `https://example.invalid/${p.manifest.id}-${version}.zip`, sha256: "0".repeat(64), size: 2048 + Object.values(p.files).join("").length,
  updated, app: null, permissions: p.manifest.permissions, needs: p.manifest.needs.map((n) => ({ name: n.name, url: n.url ?? null, required: n.required })),
});
const LISTED: IndexEntry[] = [
  entryOf(CATALOG["character-notes"]!, "1.1.0", daysAgo(2)),
  entryOf(CATALOG["outfit-of-the-day"]!, "1.0.0", daysAgo(1)),
  entryOf(CATALOG["sakura-night"]!, "1.0.0", daysAgo(12)),
  entryOf(CATALOG["build-check"]!),
];

/** `files`: a package made here, which isn't in the catalog. */
interface Inst { manifest: ExtManifest; enabled: boolean; source: string | null; at: number; agreed: string[]; taken: string[]; files?: Record<string, string>; wishes?: string[] }
const installed = new Map<string, Inst>([
  ["character-notes", { manifest: CATALOG["character-notes"]!.manifest, enabled: true, source: DEFAULT_EXT_SOURCE, at: Math.floor(Date.now() / 1000) - 86400 * 9, agreed: ["library"], taken: [] }],
]);
const trash = new Map<string, Inst>();
const storage = new Map<string, Record<string, unknown>>();

const waits = (i: Inst) => permKeys(i.manifest.permissions).filter((k) => !i.agreed.includes(k));
const view = (id: string, i: Inst): InstalledExt => ({
  id, manifest: i.manifest, kind: kindOf(i.manifest), enabled: i.enabled && !waits(i).length, pending: waits(i), taken: i.taken, made: !!i.files,
  dir: `C:\\Users\\Player\\AppData\\Roaming\\app.gachamod.desktop\\extensions\\${id}`, source: i.source, installedAt: i.at,
  linked: !!i.files, icon: i.files ? null : CATALOG[id]?.icon ?? null, problem: null,
});
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const fail = (message: string) => { throw { kind: "invalid", message }; };
const toTrash = (id: string): string | null => {
  const i = installed.get(id);
  if (!i) return null;
  const key = `${id}~${Date.now()}`;
  trash.set(key, i);
  installed.delete(id);
  return key;
};

/** Keys given out with pages and not used yet (gacha-core extensions.rs new_page_key). */
const pageKeys = new Map<string, string>();
const random = () => crypto.randomUUID().replace(/-/g, "");

/** A page as one HTML string: its CSS and scripts inlined and the bridge first, under the rules the app serves it with. */
function pageHtml(id: string, entry: string): string {
  const files = installed.get(id)?.files ?? CATALOG[id]?.files ?? {};
  const dir = entry.includes("/") ? entry.slice(0, entry.lastIndexOf("/") + 1) : "";
  const nonce = random(), key = random();
  pageKeys.set(key, id);
  let html = files[entry] ?? fail("That page isn't in the package");
  const text = (link: string) => files[inDir(dir, link)];
  html = html.replace(/<link\b[^>]*\bhref=["']([^"']+)["'][^>]*>/gi, (all, f: string) => (/stylesheet/i.test(all) && text(f) !== undefined ? `<style>${text(f)}</style>` : all));
  html = html.replace(/<script\b([^>]*?)\bsrc=["']([^"']+)["']([^>]*)><\/script>/gi, (all, a: string, f: string, c: string) =>
    (text(f) !== undefined ? `<script nonce="${nonce}"${a}${c}>${text(f)!.replace(/<\/script/gi, "<\\/script")}\n//# sourceURL=${f}\n</script>` : all));
  const net = installed.get(id)?.manifest.permissions.net.join(" ") ?? "";
  const rules = `default-src 'none'; script-src 'nonce-${nonce}'; style-src 'unsafe-inline'; img-src data: blob: https://images.gamebanana.com ${net}; connect-src 'none'; form-action 'none'; base-uri 'none'`;
  const tag = `<meta http-equiv="Content-Security-Policy" content="${rules}"><script nonce="${nonce}">${bridge.replace("__GACHAMOD_PAGE_KEY__", key)}</script>`;
  return /<head[^>]*>/i.test(html) ? html.replace(/<head[^>]*>/i, (h) => h + tag) : tag + html;
}

/** The checks Rust makes again before a page changes something (gacha-core extensions/manage.rs). */
function may(id: string, ability: string, game: string, ids: string[] = []) {
  const i = installed.get(id);
  if (!i) return fail("That extension isn't installed");
  if (!view(id, i).enabled) return fail("That extension is turned off");
  if (i.taken.includes(`manage:${ability}`) || !(i.manifest.permissions.manage as string[]).includes(ability)) return fail(`${i.manifest.name} doesn't ask for that`);
  if (i.manifest.games.length && !i.manifest.games.includes(game)) return fail(`${i.manifest.name} isn't for this game`);
  const have = new Set((demoDb.mods.get(game) ?? []).map((m: ModEntry) => m.id));
  const no = ids.find((x) => !have.has(x));
  return no === undefined ? null : fail(`There's no mod "${no}" in this game's library`);
}
const saves = async (game: string, id: string) => (await call<ModInspect>("mod_inspect", { game, id })).vars.filter((v) => v.persist);
const freeId = (id: string) => { let x = id; for (let k = 2; installed.has(x); k++) x = `${id.slice(0, 36)}-${k}`; return x; };

export function registerExtensionsDemo() {
  registerDemo({
    extensions_list: () => [...installed].map(([id, i]) => view(id, i)).sort((a, b) => a.manifest!.name.localeCompare(b.manifest!.name)),
    extensions_repos: async () => {
      await wait(350);
      return [{ source: DEFAULT_EXT_SOURCE, name: "gachamod extensions", submit: "https://github.com/imanimal/gachamod-extensions/issues/new?template=submit.yml",
        packages: LISTED, error: null, fetchedAt: Math.floor(Date.now() / 1000) }];
    },
    extensions_install: async ({ source, entry, yes }) => {
      const e = entry as IndexEntry;
      const p = CATALOG[e.id] ?? fail("That package isn't in the demo");
      await wait(500);
      const replaced = toTrash(e.id);
      const before = replaced ? trash.get(replaced) : undefined;
      installed.set(e.id, { manifest: { ...p.manifest, version: e.version }, enabled: before?.enabled ?? true, source: String(source), at: Math.floor(Date.now() / 1000),
        agreed: [...new Set([...(before?.agreed ?? []), ...(yes as string[])])], taken: before?.taken ?? [] });
      return { extension: view(e.id, installed.get(e.id)!), replaced };
    },
    extensions_peek: () => fail("Installing from a file works in the app"),
    extensions_install_file: () => fail("Installing from a file works in the app"),
    extensions_link_folder: () => fail("Linking a folder works in the app"),
    extensions_remove: ({ id }) => toTrash(String(id)),
    extensions_restore: ({ key }) => {
      const i = trash.get(String(key)) ?? fail("That copy is gone from the trash");
      const id = String(key).split("~")[0]!;
      const replaced = toTrash(id);
      trash.delete(String(key));
      installed.set(id, i);
      return { extension: view(id, i), replaced };
    },
    extensions_set_enabled: ({ id, on, yes }) => {
      const i = installed.get(String(id));
      if (!i) return;
      if (on) i.agreed = [...new Set([...i.agreed, ...(yes as string[])])];
      if (on && waits(i).length) fail(`${i.manifest.name} asks for more than you said yes to`);
      i.enabled = !!on;
    },
    extensions_allow: ({ id, key, on }) => { const i = installed.get(String(id)); if (i) i.taken = [...i.taken.filter((k) => k !== key), ...(on ? [] : [String(key)])]; },
    extensions_page_ready: ({ id, key }) => { const of = pageKeys.get(String(key)); pageKeys.delete(String(key)); return of === id; },
    extensions_set_mods: async ({ id, game, ids, on }) => { may(String(id), "mods", String(game), ids as string[]); return call("mods_set_enabled", { game, ids, on, turnOffOthers: null }); },
    extensions_options: async ({ id, game, modId }): Promise<ExtOption[]> => {
      may(String(id), "options", String(game), [String(modId)]);
      return (await saves(String(game), String(modId))).map((v) => ({ id: `${v.ini}:${v.var}`, label: v.label, kind: v.kind, value: v.current ?? v.default, values: v.values, names: v.names ?? {} }));
    },
    extensions_set_options: async ({ id, game, modId, values }) => {
      may(String(id), "options", String(game), [String(modId)]);
      const vars = await saves(String(game), String(modId));
      const changes = Object.entries(values as Record<string, string>).map(([option, value]) => {
        const v = vars.find((x) => `${x.ini}:${x.var}` === option) ?? fail(`That mod has no option "${option}"`);
        if (!v.values.includes(value)) fail(`"${value}" isn't one of ${v.values.join(", ")}`);
        const at = (x: string) => ({ ini: v.ini, var: v.var, value: x });
        return { id: option, was: at(v.current ?? v.default ?? v.values[0] ?? "0"), now: at(value), label: v.label };
      });
      for (const c of changes) await call("mod_set_var", { game, id: modId, value: c.now });
      return changes;
    },
    extensions_profiles: ({ id, game }) => { may(String(id), "profiles", String(game)); return call("profiles_list", { game }); },
    extensions_use_profile: async ({ id, game, profile }) => {
      may(String(id), "profiles", String(game));
      if (!(await call<Profile[]>("profiles_list", { game })).some((p) => p.id === profile)) fail("There's no such profile for this game");
      return call<SwitchReport>("profile_activate", { id: profile });
    },
    extensions_save_profile: async ({ id, game, name }) => {
      may(String(id), "profiles", String(game));
      const made = await call<Profile>("profile_create", { game, name, copyFrom: null });
      return call<SwitchReport>("profile_activate", { id: made.id });
    },
    extensions_queue: ({ id, game, req }) => {
      may(String(id), "install", String(game));
      const r = req as QueueRequest;
      return call("queue_add", { req: { ...r, url: `https://gamebanana.com/dl/${r.fileId}`, alternates: [], then: [] } });
    },
    extensions_look: async ({ files }) => { await wait(120); return checkPackage((files ?? fail("Picking a .zip works in the app")) as Record<string, string>); },
    extensions_make: async ({ files, same, wish }) => {
      await wait(200);
      const f = (files ?? fail("Picking a .zip works in the app")) as Record<string, string>;
      const m = checkPackage(f), id = same ? String(same) : freeId(m.id);
      const before = same ? installed.get(id) : undefined;
      const replaced = before ? toTrash(id) : null;
      const at = Math.floor(Date.now() / 1000);
      installed.set(id, { manifest: { ...m, id }, enabled: true, source: null, at, agreed: before?.agreed ?? [], taken: before?.taken ?? [], files: f, wishes: [...(before?.wishes ?? []), ...(wish ? [String(wish)] : [])] });
      return { extension: view(id, installed.get(id)!), replaced };
    },
    extensions_made: ({ id }) => { const i = installed.get(String(id)); return { files: i?.files ?? fail("That extension wasn't made here"), others: [], wishes: i?.wishes ?? [] }; },
    extensions_themes: ({ id }) => CATALOG[String(id)]?.themes ?? [],
    extensions_needs: ({ id }) => (installed.get(String(id))?.manifest.needs ?? []).map((n): AppStatus => (
      { name: n.name, url: n.url ?? null, required: n.required, installed: false, path: null, running: n.running ? false : null, canOpen: false })),
    extensions_open_app: () => fail("That app isn't installed"),
    extensions_fetch: () => fail("The demo doesn't call other sites for extensions"),
    extensions_read_file: () => fail("The demo can't read files"),
    extensions_list_dir: () => fail("The demo can't read folders"),
    extensions_storage_get: ({ id }) => storage.get(String(id)) ?? {},
    extensions_storage_set: ({ id, key, value }) => {
      const s = { ...(storage.get(String(id)) ?? {}) };
      if (value === null || value === undefined) delete s[String(key)]; else s[String(key)] = value;
      storage.set(String(id), s);
    },
    extensions_pack_folder: () => fail("Making a package works in the app"),
    extensions_pack_theme: () => fail("Saving a package works in the app"),
    extensions_page_html: ({ id, entry }) => pageHtml(String(id), String(entry)),
  });
}
