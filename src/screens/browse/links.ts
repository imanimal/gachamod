// GameBanana links in Browse: each page's link, copying one ("Link copied"), Ctrl+Shift+C for what's on screen, and
// reading a pasted or typed link (a mod, a fixer, a member, a game's mods, a category or a character) to open it
// here, and the right-click menu of a whole page (a mod's, a creator's). The mod page's name turns into a field that
// takes a link (LinkTitle.tsx), and so do Browse's search and Ctrl+K (`linkInSearch`). Owner: BROWSE area.
import { errorText, type GameState } from "../../lib/api";
import type { MouseEvent as ReactMouseEvent } from "react";
import { categoryInfo, characterList, fileIdFromLink, parseGbLink, siteName } from "../../lib/gamebanana";
import { toolIdFromLink } from "../../lib/gbLinks";
import { allGames, currentGame, currentRoute, emitApp, go, goIn } from "../../lib/store";
import { toast } from "../../ui/toast";
import { menuHandler, type MenuEntry, type MenuItem } from "../../ui/ContextMenu";
import type { IconName } from "../../ui/Icon";
import { openExternal, wantFiles } from "./actions";
import { gbModOfRoute, getFilters, libIndexNow, openBrowse, openGbMod, openGbTool, openWithFilters, type BrowseFilters } from "./state";
import { t } from "../../lib/i18n";

const GB = "https://gamebanana.com";
export const gbModUrl = (id: number) => `${GB}/mods/${id}`;
export const gbToolUrl = (id: number) => `${GB}/tools/${id}`;
export const gbMemberUrl = (id: number) => `${GB}/members/${id}`;
export const gbGameModsUrl = (gbId: number) => `${GB}/mods/games/${gbId}`;
export const gbCategoryUrl = (id: number) => `${GB}/mods/cats/${id}`;

/** Copy a link and say so. When the clipboard API refuses (the window isn't focused), the old copy command does it. */
export function copyLink(url: string) { copy(url, t("Link copied")); }
function copy(text: string, done: string) {
  navigator.clipboard.writeText(text).then(() => toast(done))
    .catch(() => { if (copyCommand(text)) toast(done); else toast(t("Couldn't copy to the clipboard"), true); });
}

function copyCommand(text: string): boolean {
  const back = document.activeElement as HTMLElement | null;
  const box = document.createElement("textarea");
  box.value = text;
  box.readOnly = true;
  box.style.cssText = "position:fixed;left:-9999px;top:0;opacity:0";
  document.body.appendChild(box);
  box.select();
  let ok = false;
  try { ok = document.execCommand("copy"); } catch { /* not allowed */ }
  box.remove();
  back?.focus?.({ preventScroll: true });
  return ok;
}

/** "Copy link to this mod", first in every menu of a GameBanana mod. `here`: on its own page, where Ctrl+Shift+C does
 *  the same. */
export const copyModLink = (url: string, here = false): MenuItem =>
  ({ label: t("Copy link to this mod"), icon: "link", keys: here ? "Ctrl+Shift+C" : undefined, onClick: () => copyLink(url) });
/** "Copy name", under the link in the same menus. */
export const copyModName = (name: string): MenuItem => ({ label: t("Copy name"), icon: "copy", onClick: () => copy(name, t("Name copied")) });

// ── reading a link ──

export type BrowseLink =
  | { kind: "mod"; id: number }
  | { kind: "tool"; id: number }
  | { kind: "member"; id: number }
  | { kind: "game"; gbId: number }
  | { kind: "category"; id: number };

/** What a pasted or typed link points at: a mod (every shape parseGbLink reads, or a bare mod id), a fixer, a member,
 *  a game's mods ("/mods/games/8552" or "/games/8552") or a category ("/mods/cats/18140", characters too). Null for
 *  anything else. */
export function readBrowseLink(text: string): BrowseLink | null {
  const s = (text ?? "").trim();
  if (/^\d{1,9}$/.test(s)) return Number(s) > 0 ? { kind: "mod", id: Number(s) } : null;
  const mod = parseGbLink(s);
  if (mod) return mod.modId > 0 ? { kind: "mod", id: mod.modId } : null;
  const tool = toolIdFromLink(s);
  if (tool) return { kind: "tool", id: tool };
  const bare = s.replace(/^gachamod:(\/\/)?/i, "").split(/[?#]/)[0]!;
  const m = /^(?:https?:\/\/)?(?:www\.)?gamebanana\.com\/(members|mods\/cats|mods\/games|games)\/(\d+)(?:[/,]|$)/i.exec(bare);
  const id = m ? Number(m[2]) : 0;
  if (!m || !(id > 0)) return null;
  const kind = m[1]!.toLowerCase();
  return kind === "members" ? { kind: "member", id } : kind === "mods/cats" ? { kind: "category", id } : { kind: "game", gbId: id };
}

const gameFor = (gbId: number): GameState | null => allGames().find((g) => g.gamebananaId === gbId) ?? null;

/** Browse for a game with only these filters, switching to the game. */
function openSection(g: GameState, f: Partial<BrowseFilters>) {
  if (currentGame()?.id === g.id) { openBrowse(g.id, f); return; }
  openWithFilters(g.id, f);
  goIn(g.id, { view: "browse" });
}

/** Open a link readBrowseLink read, in Browse. Resolves to why it couldn't, or null once it's open. */
export async function openBrowseLink(link: BrowseLink): Promise<string | null> {
  switch (link.kind) {
    case "mod": {
      const r = currentRoute();
      if (r.view === "browse") { const { toolId: _, ...rest } = r; go({ ...rest, modId: link.id }); }
      else go({ view: "browse", modId: link.id });
      return null;
    }
    case "tool": openGbTool(link.id); return null;
    case "member": go({ view: "browse", user: link.id }); return null;
    case "game": {
      const g = gameFor(link.gbId);
      if (!g) return t("gachamod doesn't manage that game");
      openSection(g, {});
      return null;
    }
    case "category": {
      let info: Awaited<ReturnType<typeof categoryInfo>>;
      try { info = await categoryInfo(link.id); } catch (e) { return errorText(e); }
      if (!info) return t("GameBanana doesn't have that category");
      const g = info.game ? gameFor(info.game.id) : null;
      if (!g) return info.game?.name ? t("That's for {game}, which gachamod doesn't manage", { game: info.game.name }) : t("gachamod doesn't manage that game");
      // a character's category is that character's filter
      const char = (await characterList(g.id).catch(() => [])).find((c) => c.id === link.id);
      openSection(g, char ? { character: char.name } : { category: { id: info.id, name: info.name, icon: info.icon } });
      return null;
    }
  }
}

/** Open a link from a page or a message: what gachamod shows itself (a mod, a fixer, a creator, a category, a game's mods) opens
 *  here, anything else in the browser. */
export function openLink(url: string) {
  const link = readBrowseLink(url);
  if (!link) openExternal(url);
  else if (link.kind === "mod") openGbMod(link.id);
  else void openBrowseLink(link).then((why) => { if (why) openExternal(url); });
}

// ── a link in a search ──

/** GameBanana pages that gachamod doesn't show, by their part of the address. */
const PAGES: Record<string, () => string> = {
  wips: () => t("Work in progress"), sounds: () => t("Sound"), tuts: () => t("Tutorial"), questions: () => t("Question"), threads: () => t("Forum thread"),
  requests: () => t("Request"), studios: () => t("Studio"),
};
/** What a link that gachamod can't open leads to ("Tutorial on GameBanana", "mega.nz"), and its address for a browser. */
function linkAway(link: string): { what: string; url: string; gb: boolean } {
  const s = link.replace(/^gachamod:(\/\/)?/i, ""), url = /^https?:\/\//i.test(s) ? s : `https://${s}`;
  let host = "", path = "";
  try { const u = new URL(url); host = u.hostname.replace(/^www\./, ""); path = u.pathname; } catch { /* no address */ }
  const gb = host === "gamebanana.com";
  const page = fileIdFromLink(url) ? t("File") : PAGES[path.split("/")[1]?.toLowerCase() ?? ""]?.() ?? t("Page");
  return { what: gb ? t("{page} on GameBanana", { page }) : siteName(host), url, gb };
}

export const inBrowser = (url: string) => ({ label: t("Open in browser"), run: () => openExternal(url) });
/** Say what a link that gachamod can't open is, with a button for the browser. */
export function sayLinkAway(link: string) {
  const { what, url, gb } = linkAway(link);
  // one another program handed over
  if (!gb && /^gachamod:/i.test(link)) { toast(t("That isn't a GameBanana mod link"), true); return; }
  toast(fileIdFromLink(url) ? t("That link is only a file, without the mod. Paste the link of the mod's page instead")
    : gb ? t("{what}. gachamod only opens mods, fixers and creators there", { what }) : t("That's a link to {site}. gachamod only opens links to GameBanana", { site: what }), true, inBrowser(url));
}

export interface SearchLink {
  /** Its row in Ctrl+K. */
  title: string; icon: IconName; run: () => void;
  /** What a page is that only a browser can show ("Tutorial on GameBanana"). */
  hint?: string;
  /** Open it from Browse's search: a page only a browser can show says what it is first. */
  open: () => void;
}

/** What a search holds when it is a link: a GameBanana mod, file, creator, fixer or section opens here, a 1-click link opens its
 *  mod's page (it isn't installed from a search), and any other link goes to the browser. Null for words to search for. */
export function linkInSearch(text: string): SearchLink | null {
  const s = text.trim();
  if (/\s/.test(s) || !/^(?:(?:https?:\/\/|www\.)[^/]+\.\w\w|gachamod:|gamebanana\.com\/)/i.test(s)) return null;
  const link = readBrowseLink(s);
  if (!link) {
    if (/^gachamod:/i.test(s) && !/gamebanana\.com/i.test(s)) return null;
    const { what, url } = linkAway(s);
    return { title: t("Open in your browser"), hint: what, icon: "external", run: () => openExternal(url), open: () => sayLinkAway(s) };
  }
  const run = link.kind === "mod" ? () => {
    if (parseGbLink(s)?.fileId) wantFiles();
    // checks its game first (OnlineOverlays)
    emitApp({ type: "open-gb-link", url: gbModUrl(link.id) });
  } : () => { void openBrowseLink(link).then((why) => { if (why) toast(why, true, inBrowser(linkAway(s).url)); }); };
  const title = link.kind === "mod" ? t("Open this mod") : link.kind === "tool" ? t("Open this fixer") : link.kind === "member" ? t("Open this creator") : t("Open this in Browse");
  return { title, icon: link.kind === "member" ? "user" : "browse", run, open: run };
}

/** Whether a field's text changed by more than a key does: pasted or dropped in. */
export const isPaste = (was: string, now: string) => Math.abs(now.length - was.length) !== 1;

// ── the page on screen ──

/** The GameBanana link of what's on screen: an open mod or fixer page, a GameBanana mod's details in Mods, a
 *  creator's page, Browse's game, character or category, or a character's Online tab. Null elsewhere. */
export async function pageLink(): Promise<string | null> {
  const r = currentRoute();
  const g = currentGame();
  const mod = gbModOfRoute(r);
  if (mod) return gbModUrl(mod);
  if (typeof r.toolId === "number" && r.toolId > 0) return gbToolUrl(r.toolId);
  if (!g) return null;
  if (r.view === "library" && typeof r.modId === "string") {
    for (const list of libIndexNow(g.id).byMod.values()) {
      const m = list.find((x) => x.id === r.modId);
      if (m?.source?.modId) return gbModUrl(m.source.modId);
    }
    return null;
  }
  const charLink = async (name: string) => {
    const c = (await characterList(g.id).catch(() => [])).find((x) => x.name.toLowerCase() === name.toLowerCase());
    return c ? gbCategoryUrl(c.id) : null;
  };
  if (r.view === "library" && r.character && r.tab === "online") return charLink(r.character);
  if (r.view !== "browse") return null;
  if (r.user) return gbMemberUrl(r.user);
  if (r.tab === "foryou") return g.gamebananaId ? gbGameModsUrl(g.gamebananaId) : null;
  const f = getFilters(g.id);
  if (f.character) return (await charLink(f.character)) ?? (g.gamebananaId ? gbGameModsUrl(g.gamebananaId) : null);
  if (f.category) return gbCategoryUrl(f.category.id);
  return g.gamebananaId ? gbGameModsUrl(g.gamebananaId) : null;
}

/** Ctrl+Shift+C anywhere copies the link of what's on screen (pageLink). Returns the stop. */
export function watchCopyLinkKey(): () => void {
  const down = (e: KeyboardEvent) => {
    if (!(e.ctrlKey || e.metaKey) || !e.shiftKey || e.altKey || e.repeat || (e.code !== "KeyC" && e.key.toLowerCase() !== "c")) return;
    e.preventDefault();
    void pageLink().then((url) => { if (url) copyLink(url); else toast(t("Nothing here has a GameBanana link")); });
  };
  window.addEventListener("keydown", down);
  return () => window.removeEventListener("keydown", down);
}

/** A page's right-click menu (a mod's, a creator's) from anywhere inside `within`, but not from a field (its own Cut,
 *  Copy and Paste), a link in GameBanana text (Open link and Copy link) or selected text (the shell's Copy and
 *  Search). Things with their own menu inside (a card, a creator's name) stop the event before it gets here. */
export function pageMenu(e: ReactMouseEvent, within: string, items: () => MenuEntry[]) {
  const el = e.target as HTMLElement;
  // the backdrop, and layers over the page (the lightbox, a file's menu) aren't the page
  if (!el.closest?.(within) || el.closest("input, textarea, [contenteditable='true'], [contenteditable='']")) return;
  const sel = window.getSelection();
  if (sel && sel.toString().trim() && sel.containsNode(el, true)) return;
  const a = el.closest<HTMLElement>("[data-href]");
  const href = a?.getAttribute("data-href");
  if (a && href) {
    menuHandler(() => [
      { label: t("Open link"), icon: readBrowseLink(href) ? "browse" : "external", title: href, onClick: () => a.click() },
      { label: t("Copy link"), icon: "link", onClick: () => copyLink(href) },
    ])(e);
    return;
  }
  menuHandler(items)(e);
}
