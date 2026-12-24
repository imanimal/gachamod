// The demo's stand-in for the checks a package goes through in Rust (gacha-core extensions.rs `check`, extensions/made.rs
// `page_faults`): the ones a chatbot's answer fails most, in the same words. The app never uses this.
// Owner: EXTENSIONS area.
import type { ExtManifest } from "../api/extensions";

const blank = { format: 1, homepage: null, icon: null, app: null, description: "", games: [], themes: [], characterTab: null, page: null, menus: [],
  permissions: { library: false, player: false, net: [], files: [], manage: [] }, needs: [] };
export const manifestOf = (m: { permissions?: object; [k: string]: unknown }): ExtManifest =>
  ({ ...blank, ...m, permissions: { ...blank.permissions, ...m.permissions } } as unknown as ExtManifest);

const ABILITIES = ["mods", "options", "profiles", "install", "menu"];
const fail = (message: string): never => { throw { kind: "invalid", message }; };

export function checkPackage(files: Record<string, string>): ExtManifest {
  const names = Object.keys(files);
  if (!names.length) fail("The answer has no files");
  for (const n of names) {
    if (/^[/\\]|[:<>"|?*]/.test(n) || n.split(/[\\/]/).some((p) => /^[. ]+$/.test(p))) fail(`"${n}" isn't a path inside the package`);
    if (!/\.(html?|m?js|css|json|txt|md|svg)$/i.test(n)) fail(`A package can't have "${n}". Text files can be .html, .htm, .js, .mjs, .css, .json, .txt, .md, .svg`);
  }
  if (!files["extension.json"]) fail("There's no extension.json in the answer");
  let raw: Record<string, unknown> = {};
  try { raw = JSON.parse(files["extension.json"]!) as Record<string, unknown>; } catch (e) { fail(`extension.json can't be read: ${e instanceof Error ? e.message : String(e)}`); }
  const m = manifestOf(raw);
  if (!/^[a-z0-9][a-z0-9-]{0,38}[a-z0-9]$/.test(m.id ?? "")) fail("The package id must be 2 to 40 lower case letters, digits, and dashes, like \"build-notes\"");
  if (!m.name?.trim()) fail("The package needs a name of up to 60 characters");
  if (!/^v?\d+(\.\d+){0,2}/.test(m.version ?? "")) fail(`"${m.version}" isn't a version like 1.0.0`);
  if (!m.author?.trim()) fail("The package needs an author of up to 60 characters");
  const unknown = m.permissions.manage.find((a) => !ABILITIES.includes(a));
  if (unknown !== undefined) fail(`"${unknown}" isn't something permissions.manage can list. The choices are ${ABILITIES.join(", ")}`);
  if (m.menus.length && !m.permissions.manage.includes("menu")) fail("Add \"menu\" to permissions.manage to use menus");
  if (!m.page && !m.characterTab && !m.menus.length && !m.themes.length) fail("The package adds nothing. List themes, a characterTab, a page, or menus");
  for (const [what, entry] of [["characterTab's entry", m.characterTab?.entry], ["page's entry", m.page?.entry], ...m.menus.map((x) => [`The page of the menu entry "${x.id}"`, x.entry])] as const) {
    if (entry && !files[entry]) fail(`${what} "${entry}" is missing from the package`);
  }
  if (m.menus.some((x) => !x.entry) && !m.page) fail(`The menu entry "${m.menus.find((x) => !x.entry)!.id}" opens nothing. Give it an "entry", or give the package a "page"`);
  for (const n of names.filter((x) => /\.html?$/i.test(x))) pageFaults(n, files);
  return m;
}

function pageFaults(page: string, files: Record<string, string>) {
  const doc = new DOMParser().parseFromString(files[page]!, "text/html");
  for (const el of doc.querySelectorAll("*")) {
    const on = [...el.attributes].find((a) => /^on[a-z]+$/.test(a.name));
    if (on) fail(`${page} has ${on.name}="..." on a <${el.tagName.toLowerCase()}>, which gachamod blocks. Use addEventListener in a .js file of the package`);
  }
  for (const s of doc.querySelectorAll("script")) {
    if (!s.hasAttribute("src") && s.textContent!.trim() && (!s.type || s.type === "module" || s.type.includes("javascript"))) {
      fail(`${page} has a script written in the page, which gachamod blocks. Put it in a .js file of the package and load it with <script src="..."></script>`);
    }
  }
  const dir = page.includes("/") ? page.slice(0, page.lastIndexOf("/") + 1) : "";
  for (const el of doc.querySelectorAll("script[src], link[rel=stylesheet][href], img[src]")) {
    const link = el.getAttribute(el.tagName === "LINK" ? "href" : "src")!;
    if (/^(data|blob):/.test(link) || !link) continue;
    if (/^(https?:)?\/\//i.test(link)) { if (el.tagName !== "IMG") fail(`${page} loads ${link} from the web, which gachamod blocks. Put the file in the package`); continue; }
    if (files[inDir(dir, link)] === undefined && !/\.(png|jpe?g|webp|gif)$/i.test(link)) fail(`${page} loads "${link}", which isn't in the package`);
  }
}
/** A link in a page as a path in the package. */
export const inDir = (dir: string, link: string) => decodeURIComponent(new URL(link.split(/[?#]/)[0]!, `http://x/${dir}`).pathname.slice(1));
