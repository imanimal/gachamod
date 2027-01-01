// GameBanana's public API (apiv11, no key, CORS allowed), called straight from the UI in Tauri and in the browser demo.
// Owner: BROWSE area (docs/spec.md, "Downloads and Browse"; API notes in docs/research.md, section 2).
// Every function caches in memory (and sessionStorage/localStorage where noted) and never throws for a missing
// optional field. The signatures below are the contract other areas compile against: keep them.
import { isBlocked, isBlockedLink, isBlockedRecord, withoutBlocked } from "./blockedMods";
import { useEffect, useState } from "react";
import { directFiles, type DirectFiles, type GameId, type ModEntry } from "./api";
import { saysAll, spellings } from "./shortForms";
import { textureOnly } from "./textureOnly";
import { library } from "./api/library";
import { queue, type InstallMeta, type QueueItem, type QueueRequest } from "./api/online";
import { currentGame, emitApp } from "./store";
import { HOLD, joins, tied, track } from "./activity";
import { background } from "./clickWait";
import { localJob } from "./progress";
import { doneHint } from "../shell/hints";
import { hasEditions, rightEdition, sameEdition } from "./editions";
import { USUAL_LOOK, findOutfit, outfitsOf, words, type Outfit } from "./outfits";
import { keptAlready, queuedFor } from "./needs";
import { t } from "./i18n";
import { isAdult, noteRatings } from "./adult";
import { note as noteUsage } from "./telemetry";
import { attrStyle, inlineStyle } from "./inlineStyle";
import { profileSupport, supportInHtml, type SupportLink } from "./creatorSupport";

export const GB = "https://gamebanana.com/apiv11";

export interface GbGameInfo { id: number; name: string; icon: string | null; banner: string | null }

/** One image at the sizes GameBanana serves. Any of them may be missing; `full` always exists. */
export interface GbImage { full: string; s100?: string; s220?: string; s530?: string; s800?: string; caption?: string; width?: number; height?: number }

export interface GbUser {
  id: number; name: string; avatar: string | null; url: string;
  /** Their name style on GameBanana, when the record carries it (mod lists and pages do). */
  style?: GbNameStyle | null;
  /** The avatar GameBanana swaps in on hover. */
  hoverAvatar?: string | null;
  /** Their signature picture (comments carry it). */
  sig?: string | null;
}

export interface GbCategoryRef { id: number; name: string; icon: string | null }

/** A mod in a list (Mod/Index, Util/Search/Results). */
export interface GbCard {
  id: number;
  name: string;
  url: string;
  image: GbImage | null;
  submitter: GbUser | null;
  category: GbCategoryRef | null;
  /** The character when the category is one of the game's character categories. */
  character: string | null;
  likes: number;
  views: number;
  downloads: number | null;
  added: number;
  updated: number;
  /** Marked for adults or rated: GameBanana's mark or any content rating. lib/adult.ts decides what it gets. */
  nsfw: boolean;
  /** How GameBanana shows it to guests ("warn": skimpy attire to sexual content, "hide": nudity and up). */
  rated?: "show" | "warn" | "hide";
  /** The list it came from can't say whether it's rated (Mod/Multi): lib/adult.ts reads its page when that matters. */
  unsure?: boolean;
  version: string | null;
  /** A skin filed under no character (straight in Skins, or in Characters with no name): "Other" counts it. */
  unfiled?: boolean;
  /** Comments on GameBanana (_nPostCount). */
  comments?: number;
  /** GameBanana featured it at some point. */
  featured?: boolean;
  /** The game it belongs to (lists across games, like a creator's page). */
  game?: { id: number; name: string } | null;
  /** What sort of mod it is (kindOf). */
  kind?: GbKind;
}

/** "outfit": character outfits and model edits. "texture": recolors, makeup, face and texture-only edits. "tool":
 *  shaders, effect removers, camera and other fixes. "other": NPCs, Bangboo, objects and the rest. */
export type GbKind = "outfit" | "texture" | "weapon" | "tool" | "ui" | "other";

export interface GbFile {
  id: number;
  name: string;
  size: number;
  description: string;
  added: number;
  downloads: number;
  md5: string | null;
  downloadUrl: string;
  /** GameBanana's virus scan result: "clean", "suspicious", "pending" or similar; null when absent. */
  analysis: string | null;
  /** That scan found something: such a file is never installed. */
  flagged?: boolean;
  archived: boolean;
  /** What GameBanana's file check noticed, in words ("Has program files (3)"). */
  warnings?: string[];
}

/** Another place the author has the mod at ("Alternate File Sources" on its page). `label`: what they call it, else the site. */
export interface GbSource { url: string; host: string; label: string }

export interface GbMod extends GbCard {
  summary: string | null;
  descriptionHtml: string;
  images: GbImage[];
  files: GbFile[];
  sources?: GbSource[];
  superCategory: GbCategoryRef | null;
  /** Its content ratings' keys ("sa", "nu"; lib/adult.ts RATINGS has the names). */
  ratings: string[];
  visibility: "show" | "warn" | "hide";
  updatesCount: number;
  game: { id: number; name: string } | null;
  /** A GameBanana tool (a fixer, a script) rather than a mod: it is downloaded, never installed. */
  tool?: boolean;
  /** Members subscribed to it on GameBanana (_nSubscriberCount). */
  subscribers?: number;
  /** Thanks its creator got for it (_nThanksCount). */
  thanks?: number;
  /** Mods it needs, then the ones its text links to (`neededMods`). */
  needs?: NonNullable<InstallMeta["needs"]>;
  about?: GbAbout;
}

/** What a page says beyond the mod itself (screens/browse/About.tsx). The texts are the author's HTML: sanitizeHtml first. */
export interface GbAbout {
  credits: Array<{ group: string; people: Array<{ id: number | null; name: string; role: string | null }> }>;
  /** Its name ("CC BY-NC-ND 4.0") or the author's own words, and the page it links to. */
  licence: { text: string; url: string | null } | null;
  /** What others may do with it, what they ask the author for first, and what not, in GameBanana's words. */
  uses: { yes: string[]; ask: string[]; no: string[] };
  /** Videos and other links beside the description. */
  media: string;
  /** The author says it came from another game. */
  ported: boolean;
  feedback: string;
  devNotes: string;
}

export interface GbUpdate { id: number; name: string; version: string | null; added: number; changes: Array<{ cat: string; text: string }>; text: string }

/** "popular" and "downloads" are most downloaded of all time; "week" and "month" are the most liked mods added in
 *  the last 7 or 30 days (gathered from the newest pages, GameBanana has no such sort). "relevance" is the best match
 *  for a search (most downloaded without one). "ripe" is the Ripe tab of a game's page on GameBanana: new and
 *  recently updated mods, the ones getting attention first (latest changed first for a category, member or search). */
export type GbSort = "relevance" | "ripe" | "popular" | "newest" | "updated" | "downloads" | "likes" | "views" | "week" | "month";

export interface ListQuery {
  /** 0 lists every game (a creator's mods everywhere). */
  gbGameId: number;
  /** Only this member's mods. */
  submitterId?: number | null;
  page: number;
  /** Up to 50 for lists; search returns 15 per page whatever this says. */
  perPage?: number;
  sort?: GbSort;
  categoryId?: number | null;
  search?: string;
  signal?: AbortSignal;
  /** Somebody is looking at this list: it doesn't stand in line behind what other screens and the start ask for. */
  urgent?: boolean;
  /** Hears a page that takes several questions (the Ripe feed) as it comes in, from its first mod on without a gap. */
  onPart?: (items: GbCard[]) => void;
}

export interface ListResult { items: GbCard[]; total: number; complete: boolean }

// ── requests: at most 4 at once and 4 more for the list on screen, one retry on a server error or a dropped connection, abortable ──

const OFFLINE = t("GameBanana didn't answer. Check your connection and try again.");
type Json = Record<string, unknown>;

const AT_ONCE = 4, WITH_URGENT = 8;
let inFlight = 0;
const waiting: Array<{ go: () => void; urgent: boolean }> = [];

function abortError(): Error { return new DOMException("Aborted", "AbortError"); }
export const isAbort = (e: unknown): boolean => e instanceof DOMException && e.name === "AbortError";
/** GameBanana answered 404: the page (a mod, a member) isn't there. */
export const isNotFound = (e: unknown): boolean => e instanceof Error && (e as Error & { notFound?: boolean }).notFound === true;

async function acquire(signal?: AbortSignal, urgent = false): Promise<void> {
  if (inFlight < (urgent ? WITH_URGENT : AT_ONCE)) { inFlight++; return; }
  await new Promise<void>((resolve, reject) => {
    const me = { go: () => { signal?.removeEventListener("abort", stop); inFlight++; resolve(); }, urgent };
    const stop = () => { const i = waiting.indexOf(me); if (i >= 0) waiting.splice(i, 1); reject(abortError()); };
    if (signal?.aborted) { reject(abortError()); return; }
    signal?.addEventListener("abort", stop, { once: true });
    waiting.push(me);
  });
}
function release() {
  inFlight--;
  const first = waiting.findIndex((w) => w.urgent), i = first >= 0 ? first : inFlight < AT_ONCE ? 0 : -1;
  if (i >= 0) waiting.splice(i, 1)[0]?.go();
}

function pause(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) { reject(abortError()); return; }
    const timer = setTimeout(() => { signal?.removeEventListener("abort", stop); resolve(); }, ms);
    const stop = () => { clearTimeout(timer); reject(abortError()); };
    signal?.addEventListener("abort", stop, { once: true });
  });
}

/** Whatever was pressed for it waits from the moment it asks, its turn among the four included (lib/clickWait.ts). */
const getJson = (url: string, signal?: AbortSignal, urgent?: boolean): Promise<unknown> => tied(askJson(url, signal, urgent), { what: t("Waiting on GameBanana"), hold: HOLD.gb });

const notHere = () => Object.assign(new Error(t("gachamod doesn't have this mod.")), { notFound: true });

/** How often GameBanana was asked in this session. */
let questions = 0;

async function askJson(url: string, signal?: AbortSignal, urgent?: boolean): Promise<unknown> {
  if (isBlockedLink(url)) throw notHere();
  questions++;
  await acquire(signal, urgent);
  try {
    for (let attempt = 0; ; attempt++) {
      let r: Response;
      try {
        // a connection that goes quiet fails after 30 seconds instead of waiting forever
        const quiet = AbortSignal.timeout(30_000);
        r = await track(fetch(url, { signal: signal ? AbortSignal.any([signal, quiet]) : quiet, headers: { Accept: "application/json" } }),
          t("Waiting on GameBanana"), HOLD.gb);
      } catch (e) {
        if (signal?.aborted) throw abortError();
        if (isAbort(e) || (e instanceof DOMException && e.name === "TimeoutError")) {
          throw new Error(t("GameBanana didn't answer for 30 seconds. Check your connection, or try again in a minute."));
        }
        if (attempt === 0) { await pause(800, signal); continue; }
        throw new Error(OFFLINE);
      }
      if (r.status >= 500 && attempt === 0) { await pause(800, signal); continue; }
      if (r.status === 404) throw Object.assign(new Error(t("GameBanana doesn't have that page. Somebody may have removed it.")), { notFound: true });
      if (!r.ok) throw new Error(t("GameBanana answered with an error ({status}). Try again in a minute.", { status: String(r.status) }));
      let body: unknown;
      try { body = await r.json(); } catch { throw new Error(t("GameBanana sent something gachamod couldn't read. Try again in a minute.")); }
      if (body && typeof body === "object" && "_sErrorCode" in body) {
        throw new Error(t("GameBanana didn't accept the request ({code}). Try again in a minute.", { code: String((body as Json)._sErrorCode) }));
      }
      if (isBlockedRecord(body)) throw notHere();
      return withoutBlocked(body, url.startsWith(`${GB}/Mod/`));
    }
  } finally { release(); }
}

// ── caches ──

const memo = new Map<string, { at: number; value: unknown }>();
const MIN5 = 5 * 60_000;

async function cached<T>(key: string, ttl: number, load: () => Promise<T>): Promise<T> {
  const hit = memo.get(key);
  if (hit && Date.now() - hit.at < ttl) return hit.value as T;
  const value = await load();
  memo.set(key, { at: Date.now(), value });
  if (memo.size > 400) { const first = memo.keys().next().value; if (first !== undefined) memo.delete(first); }
  return value;
}

function storeGet<T>(store: "local" | "session", key: string, ttl: number): T | null {
  try {
    const s = store === "local" ? localStorage : sessionStorage;
    const raw = s.getItem(key);
    if (!raw) return null;
    const v = JSON.parse(raw) as { at: number; value: T };
    return Date.now() - v.at < ttl ? withoutBlocked(v.value) : null;
  } catch { return null; }
}
function storeSet(store: "local" | "session", key: string, value: unknown) {
  try { (store === "local" ? localStorage : sessionStorage).setItem(key, JSON.stringify({ at: Date.now(), value })); } catch { /* storage full or blocked */ }
}

// ── parsing: every field optional, unknown shapes skipped ──

const obj = (v: unknown): Json | null => (v && typeof v === "object" && !Array.isArray(v) ? (v as Json) : null);
const arr = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);
const str = (v: unknown): string | null => (typeof v === "string" && v.trim() !== "" ? v : null);
const num = (v: unknown): number | null => (typeof v === "number" && Number.isFinite(v) ? v : typeof v === "string" && v.trim() !== "" && Number.isFinite(Number(v)) ? Number(v) : null);
const https = (u: string | null): string | null => (u && /^https:\/\//i.test(u) ? u : u && u.startsWith("//") ? `https:${u}` : null);

function catIdFromUrl(u: unknown): number | null {
  const m = typeof u === "string" ? /\/cats\/(\d+)/.exec(u) : null;
  return m ? Number(m[1]) : null;
}

function parseImage(raw: unknown): GbImage | null {
  const o = obj(raw);
  if (!o) return null;
  const direct = https(str(o._sUrl));
  if (direct) return { full: direct };
  const base = https(str(o._sBaseUrl)), file = str(o._sFile);
  if (!base || !file) return null;
  const at = (k: string) => { const f = str(o[k]); return f ? `${base}/${f}` : undefined; };
  const img: GbImage = { full: `${base}/${file}`, s100: at("_sFile100"), s220: at("_sFile220"), s530: at("_sFile530"), s800: at("_sFile800") };
  const caption = str(o._sCaption);
  if (caption) img.caption = caption;
  for (const s of ["800", "530", "220", "100"]) {
    const w = num(o[`_wFile${s}`]), h = num(o[`_hFile${s}`]);
    if (w && h) { img.width = w; img.height = h; break; }
  }
  return img;
}

function parseImages(media: unknown): GbImage[] {
  const list = Array.isArray(media) ? media : arr(obj(media)?._aImages);
  return list.map(parseImage).filter((i): i is GbImage => !!i);
}

function parseUser(raw: unknown): GbUser | null {
  const o = obj(raw);
  const id = num(o?._idRow), name = str(o?._sName);
  if (!o || id === null || !name) return null;
  const u: GbUser = { id, name, avatar: https(str(o._sAvatarUrl)), url: str(o._sProfileUrl) ?? `https://gamebanana.com/members/${id}` };
  // mod lists and pages carry the submitter's name style, upic and hover avatar
  const style = parseNameStyle(o._aSubjectShaper, o._sUpicUrl);
  if (style) u.style = style;
  const hover = styleImage(o._sHovatarUrl) ?? styleImage(o._sHdHovatarUrl);
  if (hover) u.hoverAvatar = hover;
  const sig = styleImage(o._sSigUrl);
  if (sig) u.sig = sig;
  return u;
}

function parseCategory(raw: unknown): GbCategoryRef | null {
  const o = obj(raw);
  const name = str(o?._sName);
  const id = num(o?._idRow) ?? catIdFromUrl(o?._sProfileUrl ?? o?._sUrl);
  if (!o || !name || id === null) return null;
  return { id, name, icon: https(str(o._sIconUrl)) };
}

function matchCharacter(cat: GbCategoryRef | null, chars: GbCategoryRef[]): string | null {
  if (!cat || !chars.length) return null;
  const byId = chars.find((c) => c.id === cat.id);
  if (byId) return byId.name;
  const n = cat.name.trim().toLowerCase();
  return chars.find((c) => c.name.trim().toLowerCase() === n)?.name ?? null;
}

// ── what sort of mod: from the category, the name and the files ──
//
// GameBanana only knows the category (Skins, UI, Other/Misc ...). Inside Skins a mod is an outfit unless its name says it's
// a texture edit ("Danica Darker Recolor", "arlecchino makeup", "Tanned Xiao") or its files bring no model of their own
// (textureOnly.ts, read off 18,000 mods). Nothing else tells: of the mods whose only software tag is a paint program 43%
// are whole models, and of the ones with a colour in the name 60 to 70%. A part added with "+" ("Rina Thicc + Makeup",
// "Cozy Winter Freminet (+ Serpent Spine Recolour)") doesn't count.

const K_TEXTURE = /\b(tex|re-?colou?r(s|ed)?|re-?textur(e|es|ed)|textures|make-?up|face ?(mod|edit)|refined face|eye-?lash(es)?|lipstick|nail polish|skin ?tone|shadow ?maps?|(sun-?)?tanned|tan|palette)\b/i;
export const K_TOOL = /\b(fix(es|ed)?|remov(e|er|al)|fx|reshade|shaders?|camera|lib|library|toggler|filter|map\+?|outlines?|bloom|sharpen|x-?ray|downsizer|script|fps|censor|tools?|utility|cursor|screenshot)\b/i;

/** The sort of mod (GbKind). `root` is the top category ("Skins", "UI", "Other/Misc"), `category` the most exact
 *  one ("Vesna", "Swords"), `id` the mod's. */
export function kindOf(m: { id?: number; name: string; root: string | null; category: string | null; isCharacter: boolean }): GbKind {
  const root = m.root ?? "", cat = m.category ?? "";
  if (/^\s*ui\s*$|interface|\bhud\b/i.test(root)) return "ui";
  // "(1.7 Fix)" and "[1.2 FIXED]" are version notes, not what the mod is
  if (/other|misc/i.test(root)) return K_TOOL.test(m.name.replace(/\([^)]*\)|\[[^\]]*\]/g, " ")) ? "tool" : "other";
  if (/bangboo|npc|entit|object|gadget|creature|enem|waverider|cutscene/i.test(`${root} ${cat}`)) return "other";
  if (/^\s*(swords?|claymores?|polearms?|bows?|catalysts?|weapons?|w-engines?|light ?cones?)\s*$/i.test(cat) || /weapon/i.test(root)) return "weapon";
  if (!/skin|character|playable|agent|resonator/i.test(root) && !m.isCharacter) return root ? "other" : "outfit";
  // "+ Makeup" and "(+ ...)" are extras on top of the mod
  const core = m.name.replace(/\(\s*\+[^)]*\)|\[\s*\+[^\]]*\]|\s\+\s.*$/g, " ");
  if (K_TEXTURE.test(core) && !/\bover\b|mashup|modbash/i.test(core)) return "texture";
  return m.id !== undefined && textureOnly(m.id) ? "texture" : "outfit";
}

/** How many of a list's records blockedMods.ts took out. */
const hiddenIn = (meta: Json | null): number => num(meta?._nHidden) ?? 0;

function parseCard(raw: unknown, chars: GbCategoryRef[]): GbCard | null {
  const o = obj(raw);
  const id = num(o?._idRow), name = str(o?._sName);
  if (!o || id === null || !name) return null;
  if (o._sModelName !== undefined && o._sModelName !== "Mod") return null;
  const category = parseCategory(o._aSubCategory) ?? parseCategory(o._aCategory) ?? parseCategory(o._aRootCategory);
  const visibility = str(o._sInitialVisibility);
  const added = num(o._tsDateAdded) ?? 0;
  const g = obj(o._aGame), gid = num(g?._idRow);
  const character = matchCharacter(category, chars);
  return {
    id, name, url: str(o._sProfileUrl) ?? `https://gamebanana.com/mods/${id}`,
    image: parseImages(o._aPreviewMedia)[0] ?? null,
    submitter: parseUser(o._aSubmitter),
    category,
    character,
    likes: num(o._nLikeCount) ?? 0,
    views: num(o._nViewCount) ?? 0,
    downloads: num(o._nDownloadCount),
    added,
    updated: num(o._tsDateUpdated) ?? num(o._tsDateModified) ?? added,
    nsfw: o._bHasContentRatings === true || o._bIsNsfw === true || visibility === "warn" || visibility === "hide",
    ...(visibility === "warn" || visibility === "hide" || visibility === "show"
      ? { rated: visibility === "show" && o._bIsNsfw === true ? "warn" : visibility }
      : o._bHasContentRatings === undefined ? { unsure: true } : {}),
    version: str(o._sVersion),
    comments: num(o._nPostCount) ?? 0,
    featured: o._bWasFeatured === true,
    game: g && gid !== null ? { id: gid, name: str(g._sName) ?? "" } : null,
    kind: kindOf({
      id, name, category: category?.name ?? null, isCharacter: !!character,
      root: str(obj(o._aRootCategory)?._sName) ?? str(obj(o._aSuperCategory)?._sName) ?? null,
    }),
  };
}

const WARNING_WORDS: Record<string, string> = { contains_exe: t("Has program files"), contains_dll: t("Has program libraries"), contains_script: t("Has scripts") };

function parseFile(raw: unknown, archived: boolean): GbFile | null {
  const o = obj(raw);
  const id = num(o?._idRow);
  if (!o || id === null) return null;
  const warnings = Object.entries(obj(o._aAnalysisWarnings) ?? {}).map(([k, v]) => {
    const words = WARNING_WORDS[k] ?? k.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase());
    return Array.isArray(v) && v.length ? `${words} (${v.length})` : words;
  });
  const av = str(o._sAvResult), check = str(o._sAnalysisResult), state = str(o._sAnalysisState);
  return {
    id,
    name: str(o._sFile) ?? `file-${id}`,
    size: num(o._nFilesize) ?? 0,
    description: str(o._sDescription) ?? "",
    added: num(o._tsDateAdded) ?? 0,
    downloads: num(o._nDownloadCount) ?? 0,
    md5: str(o._sMd5Checksum),
    downloadUrl: https(str(o._sDownloadUrl)) ?? `https://gamebanana.com/dl/${id}`,
    analysis: av ?? (state && state !== "done" ? "pending" : check === "ok" ? "clean" : check),
    flagged: !!av && !["clean", "unknown", "pending"].includes(av),
    archived: archived || o._bIsArchived === true,
    warnings: warnings.length ? warnings : undefined,
  };
}

// ── characters ──

/** Each game's character category, so lists can name the character without a lookup (docs/research.md 2.3). */
const CHAR_CATS: Record<string, { gb: number; cat: number }> = {
  gi: { gb: 8552, cat: 18140 }, hsr: { gb: 18366, cat: 22832 }, zzz: { gb: 19567, cat: 30305 },
  ww: { gb: 20357, cat: 29524 }, hi3: { gb: 10349, cat: 23620 }, ef: { gb: 21842, cat: 42770 },
  sp: { gb: 24145, cat: 52707 }, nte: { gb: 23012, cat: 37906 },
};

function charCatFor(game: GameId): number | null {
  const g = currentGame();
  if (g && g.id === game && g.gbCharacterCategory) return g.gbCharacterCategory;
  return CHAR_CATS[game]?.cat ?? null;
}
function charCatForGb(gbGameId: number): number | null {
  const g = currentGame();
  if (g && g.gamebananaId === gbGameId && g.gbCharacterCategory) return g.gbCharacterCategory;
  return Object.values(CHAR_CATS).find((c) => c.gb === gbGameId)?.cat ?? null;
}

// The character list is never built into the app: it is GameBanana's character categories, kept in localStorage.
// A kept list is used at once and fetched again in the background once it is a day old (stale while revalidate),
// and sooner when a mod names a character category the kept list lacks (a character added since). Screens that
// show the list hear about a new one through onCharacters / useCharacterList.

const DAY = 86_400_000;
const charLive = new Map<number, GbCategoryRef[]>();
const charFetching = new Map<number, Promise<GbCategoryRef[]>>();
const charTried = new Map<number, number>();
const charSubs = new Set<(cat: number) => void>();

const charKey = (cat: number) => `gm.gb.chars.${Object.entries(CHAR_CATS).find(([, v]) => v.cat === cat)?.[0] ?? cat}`;

function storeRead<T>(key: string): { at: number; value: T } | null {
  try { const raw = localStorage.getItem(key); return raw ? (JSON.parse(raw) as { at: number; value: T }) : null; } catch { return null; }
}

function fetchChars(cat: number): Promise<GbCategoryRef[]> {
  const running = charFetching.get(cat);
  if (running) return joins(running);
  charTried.set(cat, Date.now());
  const p = getJson(`${GB}/Mod/Categories?_idCategoryRow=${cat}&_sSort=a_to_z&_bShowEmpty=true`).then((raw) => {
    const list = arr(raw).map(parseCategory).filter((c): c is GbCategoryRef => !!c);
    if (list.length) {
      const before = charLive.get(cat);
      charLive.set(cat, list);
      storeSet("local", charKey(cat), list);
      const changed = !before || before.length !== list.length || before.some((c, i) => c.id !== list[i]?.id || c.icon !== list[i]?.icon);
      if (changed) charSubs.forEach((f) => f(cat));
    }
    return list.length ? list : charLive.get(cat) ?? [];
  }).finally(() => charFetching.delete(cat));
  charFetching.set(cat, p);
  return p;
}

async function charsForCat(cat: number | null): Promise<GbCategoryRef[]> {
  if (!cat) return [];
  const live = charLive.get(cat);
  if (live) {
    if (Date.now() - (charTried.get(cat) ?? 0) > DAY) void fetchChars(cat).catch(() => {});
    return live;
  }
  const kept = storeRead<GbCategoryRef[]>(charKey(cat));
  if (kept?.value?.length) {
    charLive.set(cat, kept.value);
    charTried.set(cat, kept.at);
    if (Date.now() - kept.at > DAY) void fetchChars(cat).catch((e) => console.warn("GameBanana characters:", e));
    return kept.value;
  }
  return fetchChars(cat);
}

/** A mod named this character category: fetch the list again when it doesn't have it (at most every 10 minutes). */
function noteCharCategory(cat: number | null, ref: GbCategoryRef | null) {
  if (!cat || !ref) return;
  const list = charLive.get(cat);
  if (!list || list.some((c) => c.id === ref.id)) return;
  if (Date.now() - (charTried.get(cat) ?? 0) < 10 * 60_000) return;
  void fetchChars(cat).catch(() => {});
}

async function charsQuiet(cat: number | null): Promise<GbCategoryRef[]> {
  try { return await charsForCat(cat); } catch (e) { console.warn("GameBanana characters:", e); return []; }
}

/** Hear when a game's character list changes (a new character on GameBanana). */
export function onCharacters(cb: (game: GameId) => void): () => void {
  const f = (cat: number) => {
    const g = Object.entries(CHAR_CATS).find(([, v]) => v.cat === cat)?.[0] ?? (currentGame()?.gbCharacterCategory === cat ? currentGame()!.id : null);
    if (g) cb(g as GameId);
  };
  charSubs.add(f);
  return () => { charSubs.delete(f); };
}

// ── the API ──

/** A game's name, icon and banner. */
export async function gameInfo(gbGameId: number): Promise<GbGameInfo | null> {
  if (!gbGameId) return null;
  const key = `gm.gb.game.${gbGameId}`;
  const stored = storeGet<GbGameInfo>("session", key, 86_400_000);
  if (stored) return stored;
  try {
    return await cached(`game:${gbGameId}`, 3_600_000, async () => {
      const o = obj(await getJson(`${GB}/Game/${gbGameId}/ProfilePage`));
      if (!o) return null;
      const media = arr(obj(o._aPreviewMedia)?._aImages).map(obj);
      const ofType = (kind: string) => https(str(media.find((m) => m?._sType === kind)?._sUrl));
      const info: GbGameInfo = { id: gbGameId, name: str(o._sName) ?? "", icon: ofType("icon") ?? https(str(o._sIconUrl)), banner: ofType("banner") ?? https(str(o._sBannerUrl)) };
      storeSet("session", key, info);
      return info;
    });
  } catch (e) {
    console.warn("GameBanana game info:", e);
    return null;
  }
}

const INDEX_SORT: Record<GbSort, string> = {
  relevance: "Generic_MostDownloaded", popular: "Generic_MostDownloaded", downloads: "Generic_MostDownloaded", newest: "Generic_Newest",
  updated: "Generic_LatestUpdated", likes: "Generic_MostLiked", views: "Generic_MostViewed",
  week: "Generic_Newest", month: "Generic_Newest",
  // the Ripe feed can't be narrowed to a category or a member: those lists go by the latest added or changed
  ripe: "Generic_LatestModified",
};
const SEARCH_ORDER: Partial<Record<GbSort, string>> = { popular: "popularity", downloads: "popularity", newest: "date", updated: "udate", ripe: "udate", week: "date", month: "date", likes: "popularity", views: "popularity" };
const WINDOW_DAYS: Partial<Record<GbSort, number>> = { week: 7, month: 30 };

/** A tool on GameBanana (a fixer, a script). */
export interface GbTool { id: number; name: string; url: string; added: number; submitter: string | null }

/** A game's newest tools on GameBanana (Fixes in Mods > Problems looks for new fixers here). Kept for an hour. */
export function gameTools(gbGameId: number): Promise<GbTool[]> {
  return cached(`tools:${gbGameId}`, 3_600_000, async () => {
    const body = obj(await getJson(`${GB}/Tool/Index?_nPage=1&_nPerpage=50&_aFilters[Generic_Game]=${gbGameId}&_sSort=Generic_Newest`));
    return arr(body?._aRecords).flatMap((raw): GbTool[] => {
      const o = obj(raw);
      const id = num(o?._idRow), name = str(o?._sName);
      if (!o || !id || !name) return [];
      return [{ id, name, url: https(str(o._sProfileUrl)) ?? `https://gamebanana.com/tools/${id}`, added: num(o._tsDateAdded) ?? 0, submitter: str(obj(o._aSubmitter)?._sName) }];
    });
  });
}

/** Likes, plus views and comments in like-sized units (a mod gets roughly one like per 80 to 100 views). */
export const attention = (c: Pick<GbCard, "likes" | "views" | "comments">) => c.likes + c.views / 100 + (c.comments ?? 0) / 2;

/** The Ripe feed's pages hold 15 records whatever is asked for. */
const FEED_PER = 15;

/** One page of a game's Ripe feed (Game/<id>/Subfeed, sort "default"): as many feed pages as fill `perPage`. */
async function ripePage(q: ListQuery, page: number): Promise<ListResult> {
  const per = Math.ceil(Math.min(50, Math.max(1, q.perPage ?? 30)) / FEED_PER);
  const first = (page - 1) * per + 1;
  // the feed moves while it's read, so a mod can come round on the next page too
  const once = (list: GbCard[]) => { const seen = new Set<number>(); return list.filter((c) => (seen.has(c.id) ? false : (seen.add(c.id), true))); };
  const here: Array<ListResult | undefined> = Array.from({ length: per });
  let told = 0;
  const parts = await Promise.all(here.map(async (_, i) => {
    const r = here[i] = await feedPage(q.gbGameId, first + i);
    // one that overtook the page before it waits for that one, so no card ever moves down
    const n = here.findIndex((p) => !p);
    if (q.onPart && n > told && !q.signal?.aborted) { told = n; q.onPart(once(here.slice(0, n).flatMap((p) => p!.items))); }
    return r;
  }));
  if (q.signal?.aborted) throw abortError();
  const items = once(parts.flatMap((p) => p.items));
  const total = Math.max(0, ...parts.map((p) => p.total));
  return { items, total, complete: parts.some((p) => p.complete) || page * per * FEED_PER >= total };
}

const feedNow = new Map<string, Promise<ListResult>>();
/** One page of the feed. It also lists requests, questions and works in progress: only mods are asked for. Browse, Home and the
 *  start ask for the same ones: a page on its way is asked for once, always goes first and is never called off, so whoever
 *  leaves doesn't take it from the others. */
function feedPage(gbGameId: number, page: number): Promise<ListResult> {
  const url = `${GB}/Game/${gbGameId}/Subfeed?_nPage=${page}&_sSort=default&_csvModelInclusions=Mod`;
  const running = feedNow.get(url);
  if (running) return joins(running);
  const p = cached(`list:${url}`, MIN5, async () => {
    const charCat = charCatForGb(gbGameId);
    const [raw, chars] = await Promise.all([getJson(url, undefined, true), charsQuiet(charCat)]);
    const o = obj(raw);
    const meta = obj(o?._aMetadata);
    const records = arr(o?._aRecords);
    const items: GbCard[] = [];
    for (const r of records) {
      const c = parseCard(r, chars);
      if (!c) continue;
      items.push(c);
      if (charCat && c.category && !c.character && catIdFromUrl(obj(obj(r)?._aRootCategory)?._sProfileUrl) === charCat) noteCharCategory(charCat, c.category);
    }
    const total = num(meta?._nRecordCount) ?? items.length;
    return { items, total: total - hiddenIn(meta), complete: meta?._bIsComplete === true || (records.length === 0 && !hiddenIn(meta)) || page * FEED_PER >= total } satisfies ListResult;
  }).finally(() => feedNow.delete(url));
  feedNow.set(url, p);
  return p;
}

/** The start of a game's Ripe list, kept between starts. `pinned`: what stood over it from prioritized creators. */
export interface GbFront { items: GbCard[]; pinned: GbCard[] }
/** How many mods of it are kept: one page as Browse asks for it. */
export const FRONT_PER = 50;
const FRONT_KEPT = 30 * 86_400_000;
const frontKey = (gbGameId: number) => `gm.gb.front.${gbGameId}`;
const fronts = new Map<number, GbFront>();
export function keptFront(gbGameId: number): GbFront | null {
  let f = fronts.get(gbGameId) ?? null;
  if (!f) { f = storeGet<GbFront>("local", frontKey(gbGameId), FRONT_KEPT); if (f?.items?.length) fronts.set(gbGameId, f); else f = null; }
  return f;
}
export function keepFront(gbGameId: number, front: GbFront) {
  if (!front.items.length) return;
  const f = { items: front.items.slice(0, FRONT_PER), pinned: front.pinned };
  fronts.set(gbGameId, f);
  storeSet("local", frontKey(gbGameId), f);
}

/** One page from GameBanana. A search with a short form in it ("cissia bh") is asked twice, as typed and written out
 *  ("cissia bottom heavy"), and the answers come as one list. */
async function rawPage(q: ListQuery, sort: GbSort, page: number): Promise<ListResult> {
  const here = currentGame(), ways = spellings(q.search ?? "", here && here.gamebananaId === q.gbGameId ? here.id : null);
  if (ways.length < 2) return onePage(q, sort, page);
  const says = (c: GbCard, as: string[]) => saysAll(`${c.name} ${c.character ?? c.category?.name ?? ""}`, as);
  const got = await Promise.allSettled(ways.map(async (search, i) => {
    const r = await onePage({ ...q, search }, sort, page);
    // as typed it's for the mods named that way ("S11 Angel of Death"): the rest GameBanana finds for two letters is noise
    return i ? { ...r, items: r.items.filter((c) => says(c, [search])) } : r;
  }));
  if (q.signal?.aborted) throw abortError();
  const ok = got.flatMap((r) => (r.status === "fulfilled" ? [r.value] : []));
  if (!ok.length) throw (got[0] as PromiseRejectedResult).reason;
  const items: GbCard[] = [], seen = new Set<number>();
  // best matches take turns; any other order is kept across both
  for (let i = 0; i < Math.max(...ok.map((r) => r.items.length)); i++) for (const r of ok) { const c = r.items[i]; if (c && !seen.has(c.id)) { seen.add(c.id); items.push(c); } }
  // written out, GameBanana also lists other characters' mods of that kind: the ones with every word go first
  const order = SORT_CMP[sort], all = new Map(items.map((c) => [c.id, says(c, ways)]));
  items.sort((a, b) => Number(all.get(b.id)) - Number(all.get(a.id)) || (order?.(a, b) ?? 0));
  return { items, total: ok.reduce((n, r) => n + r.total, 0), complete: ok.every((r) => r.complete) };
}

/** One page straight from GameBanana (no week/month gathering). */
async function onePage(q: ListQuery, sort: GbSort, page: number): Promise<ListResult> {
  const search = q.search?.trim() ?? "";
  if (sort === "ripe" && !search && q.gbGameId && !q.categoryId && !q.submitterId) return ripePage(q, page);
  let url: string;
  let perPage: number;
  if (search) {
    perPage = 15;
    url = `${GB}/Util/Search/Results?_sModelName=Mod&_sOrder=${SEARCH_ORDER[sort] ?? "best_match"}${q.gbGameId ? `&_idGameRow=${q.gbGameId}` : ""}&_sSearchString=${encodeURIComponent(search)}&_nPage=${page}`;
  } else {
    perPage = Math.min(50, Math.max(1, q.perPage ?? 30));
    url = `${GB}/Mod/Index?_nPage=${page}&_nPerpage=${perPage}&_sSort=${INDEX_SORT[sort]}`;
    if (q.gbGameId) url += `&_aFilters[Generic_Game]=${q.gbGameId}`;
    if (q.categoryId) url += `&_aFilters[Generic_Category]=${q.categoryId}`;
    if (q.submitterId) url += `&_aFilters[Generic_Submitter]=${q.submitterId}`;
  }
  const result = await cached(`list:${url}`, MIN5, async () => {
    const charCat = q.gbGameId ? charCatForGb(q.gbGameId) : null;
    const [raw, chars] = await Promise.all([getJson(url, q.signal, q.urgent), charsQuiet(charCat)]);
    const o = obj(raw);
    const meta = obj(o?._aMetadata);
    const records = arr(o?._aRecords);
    const items: GbCard[] = [];
    for (const r of records) {
      const c = parseCard(r, chars);
      if (!c) continue;
      items.push(c);
      // a character category under a root character category (zzz, ww) that the kept list lacks: a new character
      if (charCat && c.category && !c.character && catIdFromUrl(obj(obj(r)?._aRootCategory)?._sProfileUrl) === charCat) noteCharCategory(charCat, c.category);
    }
    const total = num(meta?._nRecordCount) ?? items.length;
    const complete = meta?._bIsComplete === true || (records.length === 0 && !hiddenIn(meta)) || page * perPage >= total;
    return { items, total: total - hiddenIn(meta), complete } satisfies ListResult;
  });
  // search can't filter by category or member on GameBanana's side
  if (search && (q.categoryId || q.submitterId)) {
    const cat = q.categoryId, who = q.submitterId;
    return { ...result, items: result.items.filter((c) => (!cat || c.category?.id === cat) && (!who || c.submitter?.id === who)) };
  }
  return result;
}

/** Mods added in the last `days`, most attention first: newest pages until the window ends (at most 10). */
async function windowList(q: ListQuery, days: number): Promise<GbCard[]> {
  const key = `win:${q.gbGameId}:${q.categoryId ?? ""}:${q.submitterId ?? ""}:${q.search ?? ""}:${days}`;
  return cached(key, MIN5, async () => {
    const since = Date.now() / 1000 - days * 86400;
    const out: GbCard[] = [];
    for (let p = 1; p <= 10; p++) {
      const r = await rawPage({ ...q, perPage: 50 }, "newest", p);
      out.push(...r.items.filter((c) => c.added >= since));
      const oldest = r.items.reduce((m, c) => Math.min(m, c.added), Infinity);
      if (r.complete || oldest < since || !r.items.length) break;
    }
    const seen = new Set<number>();
    return out.filter((c) => (seen.has(c.id) ? false : (seen.add(c.id), true))).sort((a, b) => attention(b) - attention(a));
  });
}

/** A page of mods for a game, newest/popular/etc., optionally in one category, by one member or matching text. */
export async function listMods(q: ListQuery): Promise<ListResult> {
  const page = Math.max(1, Math.floor(q.page || 1));
  const sort = q.sort ?? "popular";
  const days = WINDOW_DAYS[sort];
  if (!days) return rawPage(q, sort, page);
  const all = await windowList(q, days);
  const per = q.search?.trim() ? 15 : Math.min(50, Math.max(1, q.perPage ?? 30));
  const items = all.slice((page - 1) * per, page * per);
  return { items, total: all.length, complete: page * per >= all.length };
}

const SORT_CMP: Partial<Record<GbSort, (a: GbCard, b: GbCard) => number>> = {
  newest: (a, b) => b.added - a.added,
  updated: (a, b) => b.updated - a.updated,
  ripe: (a, b) => Math.max(b.added, b.updated) - Math.max(a.added, a.updated),
  likes: (a, b) => b.likes - a.likes,
  views: (a, b) => b.views - a.views,
};

/** Creators asked for at a time. The first QUICK come as fast as GameBanana answers, the others keep to EVERY ms a group: after about
 *  1,000 questions in 5 minutes GameBanana answers nobody on this PC for 10. */
const CREATORS_AT_ONCE = 8, CREATORS_QUICK = 64, CREATORS_EVERY = 3_000;

/** Mods by any of these members in one game (up to 50 newest-or-best each), a few members at a time, each group as soon as it is here, for
 *  "only creators you follow" and Home's strip. `failed`: why GameBanana didn't answer for some of a group. `stopped`: for none of it, so
 *  the rest isn't asked for. */
export async function* creatorPages(ids: number[], q: Omit<ListQuery, "page" | "submitterId">): AsyncGenerator<{ items: GbCard[]; failed: unknown; stopped: boolean }> {
  const sort = q.sort ?? "newest";
  const days = WINDOW_DAYS[sort];
  const fetchSort: GbSort = days ? "newest" : sort;
  const words = q.search?.trim().toLowerCase().split(/\s+/).filter(Boolean) ?? [], since = days ? Date.now() / 1000 - days * 86400 : 0;
  const seen = new Set<number>();
  for (let i = 0; i < ids.length; i += CREATORS_AT_ONCE) {
    const began = Date.now(), asked = questions;
    const ask = () => Promise.allSettled(ids.slice(i, i + CREATORS_AT_ONCE).map((id) => rawPage({ ...q, page: 1, search: undefined, perPage: 50, submitterId: id }, fetchSort, 1)));
    // once the first are on screen, what was pressed has its answer
    const lists = await (i ? background(ask) : ask());
    if (q.signal?.aborted) throw abortError();
    const items = lists.flatMap((l) => (l.status === "fulfilled" ? l.value.items : [])).filter((c) => !seen.has(c.id) && !!seen.add(c.id) && c.added >= since && (!words.length || cardHasWords(c, words)));
    const bad = lists.filter((l) => l.status === "rejected"), stopped = bad.length === lists.length;
    yield { items, failed: bad[0]?.reason ?? null, stopped };
    if (stopped) return;
    // what was read a moment ago asks nothing
    if (i + CREATORS_AT_ONCE >= CREATORS_QUICK && i + CREATORS_AT_ONCE < ids.length && questions > asked) await pause(Math.max(0, began + CREATORS_EVERY - Date.now()), q.signal);
  }
}

/** The cards in a sort's order. */
export function inOrder(cards: GbCard[], sort: GbSort): GbCard[] { return [...cards].sort(SORT_CMP[sort] ?? ((a, b) => attention(b) - attention(a))); }

/** `creatorPages`, all in one list. Members GameBanana fails to answer for are skipped. */
export async function listByCreators(ids: number[], q: Omit<ListQuery, "page" | "submitterId">): Promise<ListResult> {
  const lists: GbCard[][] = [];
  for await (const p of creatorPages(ids, q)) {
    if (p.stopped && !lists.length) throw p.failed;
    lists.push(p.items);
  }
  const items = inOrder(lists.flat(), q.sort ?? "newest");
  return { items, total: items.length, complete: true };
}

/** What a GameBanana page is: a mod, or a tool (fixers and scripts live under Tool). */
export type GbModel = "Mod" | "Tool";

/** Everything about one mod (Mod/<id>/ProfilePage). */
export function modPage(id: number, signal?: AbortSignal): Promise<GbMod | null> {
  return itemPage("Mod", id, signal);
}

/** The names of the files in a download (File/<id>, from GameBanana's own look inside the archive), lowercased.
 *  Null when GameBanana didn't list them. */
export async function archiveFiles(fileId: number, signal?: AbortSignal): Promise<Set<string> | null> {
  const r = (await getJson(`${GB}/File/${fileId}`, signal)) as { _aArchiveFileTree?: unknown } | null;
  const tree = r?._aArchiveFileTree;
  if (!tree || typeof tree !== "object") return null;
  const out = new Set<string>();
  // folders are objects, files are strings in arrays or under number keys
  const walk = (t: unknown) => {
    if (typeof t === "string") out.add(t.toLowerCase());
    else if (Array.isArray(t)) t.forEach(walk);
    else if (t && typeof t === "object") Object.values(t).forEach(walk);
  };
  walk(tree);
  return out.size ? out : null;
}

/** Read a mod's page fresh next time, after a like, subscription or thanks changed its counts. */
export function forgetModPage(id: number) { memo.delete(`mod:${id}`); }

/** Everything about one tool (Tool/<id>/ProfilePage, the same shape as a mod's page). */
export function toolPage(id: number, signal?: AbortSignal): Promise<GbMod | null> {
  return itemPage("Tool", id, signal);
}

const SITES: Record<string, string> = { "github.com": "GitHub", "gitlab.com": "GitLab", "codeberg.org": "Codeberg", "huggingface.co": "Hugging Face", "sourceforge.net": "SourceForge", "patreon.com": "Patreon", "nexusmods.com": "Nexus Mods", "mega.nz": "MEGA", "drive.google.com": "Google Drive",
  "mediafire.com": "MediaFire", "dropbox.com": "Dropbox", "ko-fi.com": "Ko-fi", "boosty.to": "Boosty", "youtube.com": "YouTube", "youtu.be": "YouTube", "gamebanana.com": "GameBanana", "discord.gg": "Discord" };
/** The links under "Alternate File Sources", each once. A name that says another site than the link leads to is left out. */
export function parseSources(raw: unknown): GbSource[] {
  const out: GbSource[] = [];
  for (const x of arr(raw)) {
    const o = obj(x), url = safeUrl(str(o?.url));
    if (!url || url === "https://gamebanana.com/" || out.some((s) => s.url === url)) continue;
    const host = new URL(url).hostname.replace(/^www\./, ""), says = (str(o?.description) ?? "").replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim().slice(0, 80);
    out.push({ url, host, label: says && !/^https?:/i.test(says) && !namesOtherHost(says, url) ? says : SITES[host] ?? host });
  }
  return out;
}
/** What a site is called. */
export const siteName = (host: string) => SITES[host] ?? host;

async function itemPage(model: GbModel, id: number, signal?: AbortSignal): Promise<GbMod | null> {
  if (!Number.isFinite(id) || id <= 0) return null;
  return cached(`${model === "Mod" ? "mod" : "tool"}:${id}`, MIN5, async () => {
    const o = obj(await getJson(`${GB}/${model}/${id}/ProfilePage`, signal));
    if (!o) return null;
    const gameId = num(obj(o._aGame)?._idRow);
    const charCat = gameId ? charCatForGb(gameId) : null;
    const chars = await charsQuiet(charCat);
    const card = parseCard({ ...o, _sModelName: "Mod" }, chars);
    if (!card) return null;
    const category = parseCategory(o._aCategory) ?? card.category;
    const superCategory = parseCategory(o._aSuperCategory);
    const character = (superCategory && charCat && superCategory.id === charCat && category ? category.name : null) ?? matchCharacter(category, chars);
    if (superCategory && charCat && superCategory.id === charCat) noteCharCategory(charCat, category);
    const images = parseImages(o._aPreviewMedia);
    const files = [
      ...arr(o._aFiles).map((f) => parseFile(f, false)),
      ...arr(o._aArchivedFiles).map((f) => parseFile(f, true)),
    ].filter((f): f is GbFile => !!f);
    const seen = new Set<number>();
    const unique = files.filter((f) => (seen.has(f.id) ? false : (seen.add(f.id), true))).sort((a, b) => b.added - a.added);
    const ratings = Object.keys(obj(o._aContentRatings) ?? {});
    noteRatings(id, ratings);
    const vis = str(o._sInitialVisibility);
    const visibility: GbMod["visibility"] = vis === "warn" || vis === "hide" ? vis : "show";
    const game = obj(o._aGame);
    return {
      ...card,
      category, character,
      image: images[0] ?? card.image,
      nsfw: card.nsfw || ratings.length > 0 || visibility !== "show", rated: visibility, unsure: false,
      summary: str(o._sDescription),
      descriptionHtml: str(o._sText) ?? "",
      images, files: unique, sources: parseSources(o._aAlternateFileSources), superCategory, ratings, visibility,
      updatesCount: num(o._nUpdatesCount) ?? 0,
      subscribers: num(o._nSubscriberCount) ?? 0,
      thanks: num(o._nThanksCount) ?? 0,
      needs: neededMods(id, o._aRequirements, str(o._sText) ?? ""),
      about: parseAbout(o),
      game: game && gameId !== null ? { id: gameId, name: str(game._sName) ?? "" } : null,
      ...(model === "Tool" ? { tool: true, character: null, kind: "tool" as const, url: card.url.includes("/tools/") ? card.url : `https://gamebanana.com/tools/${id}` } : {}),
    } satisfies GbMod;
  });
}

const CC = /creativecommons\.org\/(?:licenses\/([a-z-]+)\/(\d\.\d)|publicdomain\/zero\/(\d\.\d))/i;
/** The page's fields for `GbMod.about`. Left out on purpose: its tags (software used), the features it got, the
 *  embed pictures and the ripe promotion. */
export function parseAbout(o: Json): GbAbout {
  const credits = arr(o._aCredits).map(obj).filter((g): g is Json => !!g).map((g) => ({
    group: str(g._sGroupName)?.trim() ?? "",
    people: arr(g._aAuthors).map(obj).map((a) => ({ id: num(a?._idRow), name: str(a?._sName)?.trim() ?? "", role: str(a?._sRole)?.trim() ?? null })).filter((a) => a.name),
  })).filter((g) => g.people.length > 0);
  const raw = str(o._sLicense) ?? "", cc = CC.exec(raw), list = obj(o._aLicenseChecklist);
  const words = pageText(raw).replace(/\s+/g, " ").trim(), link = safeUrl(/href="([^"]+)"/i.exec(raw)?.[1] ?? null);
  const uses = (k: string) => arr(list?.[k]).filter((x): x is string => typeof x === "string" && x.trim() !== "");
  const text = str(o._sText) ?? "";
  const media = arr(o._aEmbeddedMedia).map((x) => safeUrl(str(x))).filter((u): u is string => !!u).filter((u) => { const id = youtubeId(u); return !id || !text.includes(id); })
    .map((u) => { const src = u.replace(/"/g, "%22"); return youtubeId(u) ? `<iframe src="${src}"></iframe>` : `<p><a href="${src}">${new URL(u).hostname.replace(/^www\./, "")}</a></p>`; });
  return {
    credits, media: media.join(" "), ported: o._bIsPorted === true, feedback: str(o._sFeedbackInstructions) ?? "", devNotes: str(o._sDevNotes) ?? "",
    licence: cc ? { text: cc[3] ? `CC0 ${cc[3]}` : `CC ${cc[1]!.toUpperCase()} ${cc[2]}`, url: `https://${cc[0].toLowerCase()}/` } : words ? { text: words.slice(0, 600), url: link } : null,
    uses: { yes: uses("yes"), ask: uses("ask"), no: uses("no") },
  };
}

/** Libraries that mods use (TexFx, RabbitFX, HealthBar). gachamod sees from a mod's own ini that one is missing. */
const LIBRARIES = new Set([485763, 527815, 531649, 651557, 608041, 547423]);

/** The mods a page names as needed, then the ones its text links to: a download with only textures goes into one of
 *  them. */
export function neededMods(id: number, requirements: unknown, html: string): NonNullable<GbMod["needs"]> {
  const out: NonNullable<GbMod["needs"]> = [];
  const add = (link: string, name: string, required: boolean) => {
    const n = Number(/gamebanana\.com\/mods\/(\d+)/i.exec(link)?.[1]);
    if (!n || n === id || LIBRARIES.has(n) || out.some((x) => x.id === n)) return;
    out.push({ id: n, name: /^https?:|gamebanana\.com|^\W*((the |this |that |my )?(original |main |base )?(mod|page|link|file|one|this|here|download))?\W*$/i.test(name) ? "" : name.trim(), required });
  };
  for (const r of arr(requirements)) { const [name, link] = arr(r); add(str(link) ?? "", str(name) ?? "", true); }
  // a link in the text says "here" or "this" as often as a name
  for (const m of html.matchAll(/gamebanana\.com\/mods\/\d+/gi)) add(m[0], "", false);
  return out.slice(0, 4);
}

/** A page's text without its markup. */
const pageText = (html: string) => html.replace(/<br\s*\/?>|<\/(p|li|h\d|div|tr)>/gi, "\n").replace(/<[^>]*>/g, " ").replace(/&amp;/g, "&").replace(/&(nbsp|gt|lt|quot|#0?39);/g, " ").replace(/[ \t]+/g, " ");

/** Words of a page that says to put the files into another mod's folder ("replace the original files with this mod"). Read on
 *  49 such pages: a third of them mean something else, so gachamod asks. */
const INTO_OTHER = new RegExp([
  /\b(original|base|main|og) mods?\b.{0,40}\b(required|needed|necessary|first)\b/,
  /\b(need|needs|require|requires|must|have to|please|first)\b.{0,60}\b(original|base|main|og) (mod|version|files?)\b/,
  /\b(replace|replacing|overwrite|overwriting)\b.{0,60}\b(original|base|main|his|her|their|author'?s|creator'?s)\b.{0,20}\b(mod|files?|ini|textures?|folder)\b/,
  /\b(copy|paste|drag|drop|move|put|place|extract|unzip|merge)\b.{0,90}\b(in|into|inside|to|over|with|on)\b.{0,40}\b(original|base|main|his|her|their|that)\b.{0,25}\b(mod|folder|files?)\b/,
  /\b(copy|paste|drag|drop|move|put|place|extract|unzip)\b.{0,100}\bfolder\b.{0,40}\b(replace|overwrite)\b/,
  /\b(patch|fix|add-?on) for\b.{0,50}\bmod\b/,
  /\b(does ?n.t|won.t|not) work (without|alone|on its own)\b/,
  /前置|原版mod|原mod|原模组|请自备|需要.{0,12}原|覆盖.{0,16}(原|mod)|替换.{0,16}(原|mod)|放(入|进|到).{0,20}原.{0,10}(mod|文件夹)/,
].map((r) => r.source).join("|"), "i");

/** Passwords a page gives for its archives ("password: x", "password is x", "解压密码x"). Tried only on an archive that asks
 *  for one, so a word that is none does no harm. */
export function passwordsIn(html: string): string[] {
  const text = html.replace(/<[^>]*>/g, "\n").replace(/&nbsp;/g, " ");
  const found = [...text.matchAll(/(?:\bpass\s?word|\bpasscode|解压码|密码|密碼|パスワード|비밀번호|\bпароль|\bcontraseña|\bsenha)[ \t]*(?:is\b|es\b|为|為|是|[=:：])?[ \t]*["'“「]?([\p{L}\p{N}_@#$%^&*+!?-][\p{L}\p{N}_@#$%^&*+!?.-]{1,40})/giu)];
  return [...new Set(found.map((m) => m[1]!.replace(/[.!?]+$/, "")))].slice(0, 6);
}

/** A mod's (or tool's) update posts, newest first. Rejects when GameBanana can't be read. */
export async function modUpdates(id: number, model: GbModel = "Mod"): Promise<GbUpdate[]> {
  return cached(`updates:${model}:${id}`, MIN5, async () => {
    const o = obj(await getJson(`${GB}/${model}/${id}/Updates?_nPage=1&_nPerpage=20`));
    return arr(o?._aRecords).map((r): GbUpdate | null => {
      const u = obj(r);
      const uid = num(u?._idRow);
      if (!u || uid === null) return null;
      const changes = arr(u._aChangeLog).map(obj).filter((c): c is Json => !!c)
        .map((c) => ({ cat: str(c.cat) ?? "", text: str(c.text) ?? "" })).filter((c) => c.text);
      return { id: uid, name: str(u._sName) ?? t("Update"), version: str(u._sVersion), added: num(u._tsDateAdded) ?? 0, changes, text: str(u._sText) ?? "" };
    }).filter((u): u is GbUpdate => !!u).sort((a, b) => b.added - a.added);
  });
}

export interface GbComment {
  id: number;
  author: GbUser | null;
  added: number;
  /** Raw HTML from GameBanana: always pass it through sanitizeHtml before showing it. */
  html: string;
  replies: number;
  pinned: boolean;
  /** Labels GameBanana puts on the post, like "Submitter". */
  labels: string[];
}
export interface GbCommentPage { items: GbComment[]; total: number; complete: boolean }

function parseComment(raw: unknown): GbComment | null {
  const o = obj(raw);
  const id = num(o?._idRow);
  // status "0" is a live post; others are trashed or held ("[trashed]" with no poster)
  if (!o || id === null || String(o._nStatus ?? "0") !== "0") return null;
  const html = str(o._sText);
  if (!html) return null;
  return {
    id, html, author: parseUser(o._aPoster), added: num(o._tsDateAdded) ?? 0, replies: num(o._nReplyCount) ?? 0,
    pinned: (num(o._iPinLevel) ?? 0) > 0, labels: arr(o._aLabels).filter((l): l is string => typeof l === "string"),
  };
}

async function commentPage(url: string, signal?: AbortSignal): Promise<GbCommentPage> {
  return cached(url, MIN5, async () => {
    const o = obj(await getJson(url, signal));
    const meta = obj(o?._aMetadata);
    const items = arr(o?._aRecords).map(parseComment).filter((c): c is GbComment => !!c);
    return { items, total: (num(meta?._nRecordCount) ?? items.length) - hiddenIn(meta), complete: meta?._bIsComplete === true };
  });
}

/** A mod's (or tool's) comments, 15 a page (GameBanana ignores other page sizes). `popular` matches the site's
 *  default order. */
export function modComments(id: number, page: number, sort: "popular" | "newest" = "popular", signal?: AbortSignal, model: GbModel = "Mod"): Promise<GbCommentPage> {
  return commentPage(`${GB}/${model}/${id}/Posts?_nPage=${page}&_nPerpage=15&_sSort=${sort}`, signal);
}

/** Replies to one comment, oldest first, 15 a page. */
export function commentReplies(postId: number, page: number, signal?: AbortSignal): Promise<GbCommentPage> {
  return commentPage(`${GB}/Post/${postId}/Posts?_nPage=${page}&_nPerpage=15`, signal);
}

/** The game's character categories with portrait icons (cached a day). Empty for games without one. */
export async function characterList(game: GameId): Promise<GbCategoryRef[]> {
  return charsQuiet(charCatFor(game));
}

/** How long a filter waits for the character list before it searches for the name instead. */
const CHAR_WAIT_MS = 4000;

function charsNow(game: GameId | null | undefined): GbCategoryRef[] | null {
  const cat = game ? charCatFor(game) : null;
  if (!cat) return [];
  const kept = charLive.get(cat) ?? storeRead<GbCategoryRef[]>(charKey(cat))?.value;
  return kept?.length ? kept : null;
}

/** characterList as React state, updated when GameBanana adds a character. Null while the first list loads, for at
 *  most a few seconds; then an empty list until it arrives. Games with no character category get [] at once. */
export function useCharacterListOrNull(game: GameId | null | undefined): GbCategoryRef[] | null {
  const [list, setList] = useState<GbCategoryRef[] | null>(() => charsNow(game));
  useEffect(() => {
    const now = charsNow(game);
    setList(now);
    if (!game || (now && !charCatFor(game))) return;
    let live = true;
    const timer = now ? 0 : window.setTimeout(() => { if (live) setList((l) => l ?? []); }, CHAR_WAIT_MS);
    const load = () => characterList(game).then((l) => { if (live) setList(l); });
    void load();
    const off = onCharacters((g) => { if (g === game) void load(); });
    return () => { live = false; window.clearTimeout(timer); off(); };
  }, [game]);
  return list;
}

/** useCharacterListOrNull with an empty list while it loads. */
export function useCharacterList(game: GameId | null | undefined): GbCategoryRef[] {
  return useCharacterListOrNull(game) ?? EMPTY_CHARS;
}
const EMPTY_CHARS: GbCategoryRef[] = [];

/** The game's top-level mod categories (Skins, UI, Other ...). */
export async function categories(gbGameId: number): Promise<GbCategoryRef[]> {
  if (!gbGameId) return [];
  try {
    return await cached(`cats:${gbGameId}`, 3_600_000, async () => {
      const raw = await getJson(`${GB}/Mod/Categories?_idGameRow=${gbGameId}&_sSort=a_to_z&_bShowEmpty=true`);
      return arr(raw).map(parseCategory).filter((c): c is GbCategoryRef => !!c);
    });
  } catch (e) {
    console.warn("GameBanana categories:", e);
    return [];
  }
}

/** One category's name, icon and game (ModCategory/<id>/ProfilePage), for a pasted /mods/cats/<id> link. Null when
 *  GameBanana doesn't have it. Kept an hour. */
export async function categoryInfo(id: number, signal?: AbortSignal): Promise<{ id: number; name: string; icon: string | null; game: { id: number; name: string } | null } | null> {
  if (!Number.isFinite(id) || id <= 0) return null;
  return cached(`cat:${id}`, 3_600_000, async () => {
    let o: Json | null;
    try { o = obj(await getJson(`${GB}/ModCategory/${id}/ProfilePage`, signal)); } catch (e) { if (isNotFound(e)) return null; throw e; }
    const name = str(o?._sName);
    if (!o || !name) return null;
    const g = obj(o._aGame), gid = num(g?._idRow);
    return { id, name, icon: https(str(o._sIconUrl)), game: gid ? { id: gid, name: str(g?._sName) ?? "" } : null };
  });
}

// ── Other: mods that aren't a character's skin, UI, a tool or a weapon ──

/** Where a game's Other mods are. `whole`: categories of nothing else (Objects, Bangboo Skins, NPCs, Other/Misc,
 *  whose tools the type check leaves out). `loose`: the skin categories, read for the mods filed under no character.
 *  `unfiledIn`: the categories a skin with no character sits in (those, plus a "Characters" one). */
export interface OtherPlaces { whole: number[]; loose: number[]; unfiledIn: number[] }

const UI_CAT = /^\s*ui\s*$|interface|\bhud\b/i;
const SKIN_CAT = /skin|character/i;
const NOT_SKIN = /bangboo|npc|entit|weapon/i;
const OTHER_SUB = /npc|entit|creature|object/i;

function subCategories(cat: number): Promise<GbCategoryRef[]> {
  return cached(`subcats:${cat}`, 3_600_000, async () =>
    arr(await getJson(`${GB}/Mod/Categories?_idCategoryRow=${cat}&_sSort=a_to_z&_bShowEmpty=true`)).map(parseCategory).filter((c): c is GbCategoryRef => !!c));
}

/** A game's Other categories (see OtherPlaces), kept an hour. Empty when GameBanana doesn't answer. */
export async function otherPlaces(gbGameId: number): Promise<OtherPlaces> {
  const top = await categories(gbGameId);
  const charCat = charCatForGb(gbGameId);
  const whole: number[] = [], loose: number[] = [];
  for (const c of top) {
    if (UI_CAT.test(c.name)) continue;
    if (!SKIN_CAT.test(c.name) || NOT_SKIN.test(c.name)) { whole.push(c.id); continue; }
    loose.push(c.id);
    const subs = await subCategories(c.id).catch(() => []);
    for (const s of subs) if (OTHER_SUB.test(s.name)) whole.push(s.id);
  }
  return { whole, loose, unfiledIn: charCat ? [...loose, charCat] : loose };
}

/** A skin filed under no character. */
export const isUnfiled = (c: GbCard, p: OtherPlaces) =>
  !c.character && !!c.category && (p.unfiledIn.includes(c.category.id) || /^\s*characters?\s*$/i.test(c.category.name));

/** One page of a game's Other mods: page `q.page` of each Other category, merged and sorted, with the skins filed
 *  under no character marked `unfiled`. GameBanana takes one category a request, so each page asks each category. A
 *  search asks once for the whole game; the type check sorts it. */
export async function listOther(p: OtherPlaces, q: ListQuery): Promise<ListResult> {
  const mark = (c: GbCard): GbCard => (isUnfiled(c, p) ? { ...c, unfiled: true } : c);
  if (q.search?.trim()) {
    const r = await listMods({ ...q, categoryId: null });
    return { ...r, items: r.items.map(mark) };
  }
  const one = (id: number, onlyUnfiled: boolean) => listMods({ ...q, categoryId: id, perPage: 50 })
    .then((r) => ({ ...r, items: onlyUnfiled ? r.items.filter((c) => isUnfiled(c, p)) : r.items }));
  const parts = await Promise.all([...p.whole.map((id) => one(id, false)), ...p.loose.map((id) => one(id, true))]);
  const seen = new Set<number>();
  const items = parts.flatMap((r) => r.items).map(mark).filter((c) => (seen.has(c.id) ? false : (seen.add(c.id), true)));
  const sort = q.sort ?? "popular";
  items.sort(SORT_CMP[sort] ?? ((a, b) => attention(b) - attention(a)));
  return { items, total: parts.reduce((n, r) => n + r.total, 0), complete: parts.every((r) => r.complete) };
}

// ── members (creators) ──

export interface GbMemberStats { id: number; points: number; subs: number }
export interface GbMember extends GbMemberStats {
  name: string;
  avatar: string | null;
  url: string;
  /** GameBanana's rank by points (1 is the top). */
  rank: number | null;
  title: string | null;
  joined: number | null;
  submissions: number | null;
  /** How they dressed up their name on GameBanana, or null when they didn't. */
  style: GbNameStyle | null;
  /** The avatar GameBanana swaps in while their avatar is hovered (HD when they have it). */
  hoverAvatar: string | null;
  /** Online on GameBanana right now; null when GameBanana didn't say. */
  online: boolean | null;
  /** Their own words for being online or offline ("Present"), whichever applies now; null for the plain words. */
  status: string | null;
  /** A title GameBanana's staff gave them ("End Boss"). */
  honorary: string | null;
  /** Their signature picture, shown under their posts on GameBanana. */
  sig: string | null;
  /** Their avatar on a spinning cube: turns per frame around each axis, as GameBanana draws it. */
  cube: { src: string; speed: number; axes: [number, number, number] } | null;
  /** How their hover card looks on GameBanana (Cooltip). */
  card: GbCardStyle | null;
  /** The answers on their profile ("Cat or Dog": "Cat"). */
  about: Array<{ q: string; a: string }>;
  /** Their Patreon, Ko-fi and other support pages from the donation and contact fields on their profile. */
  support: SupportLink[];
}

/** A member's name style (GameBanana's Subject Shaper, plus their upic). Plain values only, never their CSS: colours
 *  as #rrggbb, a font from GameBanana's own list, pictures from GameBanana's own hosts. */
export interface GbNameStyle {
  color: string | null;
  hoverColor: string | null;
  /** A CSS font list from GameBanana's choices ("'Courier New', monospace"). */
  font: string | null;
  /** The text effect: an outline, a drop shadow, a glow or a soft drop glow. */
  effect: GbTextEffect | null;
  effectColor: string | null;
  effectHoverColor: string | null;
  /** A picture GameBanana shows in place of their name, often an animated GIF. */
  upic: string | null;
}
export type GbTextEffect = "stroke" | "shadow" | "glow" | "dropGlow";

/** A member's hover card on GameBanana (Cooltip), as plain values. */
export interface GbCardStyle {
  font: string | null;
  effect: GbTextEffect | null;
  effectColor: string | null;
  color: string | null;
  /** #rrggbb or #rrggbbaa. */
  background: string | null;
  image: string | null;
  borderWidth: number;
  borderStyle: string | null;
  borderColor: string | null;
  link: string | null;
  linkHover: string | null;
}

/** GameBanana's name and hover card fonts, as it writes them in CSS. */
const GB_FONTS: Record<string, string> = {
  "Arial": "'Arial', 'Helvetica', sans-serif",
  "Arial Black": "'Arial Black', 'Gadget', sans-serif",
  "Comic Sans": "'Comic Sans MS', cursive",
  "Courier New": "'Courier New', monospace",
  "Georgia": "'Georgia', serif",
  "Impact": "'Impact', 'Charcoal', sans-serif",
  "Lucida Console": "'Lucida Console', 'Monaco', monospace",
  "Lucida Console Unicode": "'Lucida Sans Unicode', 'Lucida Grande', sans-serif",
  "Book Antique": "'Palatino Linotype', 'Book Antiqua', 'Palatino', serif",
  "Tahoma": "'Tahoma', 'Geneva', sans-serif",
  "Times New Roman": "'Times New Roman', 'Times', serif",
  "Trebuchet MS": "'Trebuchet MS', sans-serif",
  "Verdana": "'Verdana', 'Geneva', sans-serif",
  "MS Sans Serif": "'MS Sans Serif', 'Geneva', sans-serif",
  "MS Serif": "'MS Serif', 'New York', serif",
};
const GB_EFFECTS: Record<string, GbTextEffect> = { "Stroke": "stroke", "Drop Shadow": "shadow", "Glow": "glow", "Drop Glow": "dropGlow" };
const GB_BORDERS = new Set(["dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset"]);

/** A colour as #rrggbb (or #rrggbbaa with `alpha`), from #rgb, #rgba, #rrggbb or #rrggbbaa only. */
function styleColor(v: unknown, alpha = false): string | null {
  const s = str(v)?.trim().toLowerCase();
  if (!s || !/^#([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/.test(s)) return null;
  const full = s.length <= 5 ? `#${[...s.slice(1)].map((c) => c + c).join("")}` : s;
  return alpha || full.length === 7 ? full : full.slice(0, 7);
}
/** An https picture on one of GameBanana's own hosts, normalized (quotes and spaces escaped, so it can sit inside a
 *  CSS url("...")). */
function styleImage(v: unknown): string | null {
  const u = https(str(v));
  if (!u) return null;
  try {
    const url = new URL(u);
    const host = url.hostname;
    return url.protocol === "https:" && (host === "gamebanana.com" || host.endsWith(".gamebanana.com")) ? url.href.replace(/["'\\()\s]/g, encodeURIComponent) : null;
  } catch { return null; }
}
const styleFont = (v: unknown): string | null => GB_FONTS[str(v)?.trim() ?? ""] ?? null;
const styleEffect = (v: unknown): GbTextEffect | null => GB_EFFECTS[str(v)?.trim() ?? ""] ?? null;

/** A name style from a Subject Shaper record (`_sTextColor`, `_sTextHoverColor`, `_sFont`, `_sBorderStyle`,
 *  `_sBorderColor`, `_sBorderHoverColor`) and an upic address. Null when none of it is set or usable. */
export function parseNameStyle(shaperRaw: unknown, upicRaw?: unknown): GbNameStyle | null {
  const s = obj(shaperRaw);
  const style: GbNameStyle = {
    color: styleColor(s?._sTextColor),
    hoverColor: styleColor(s?._sTextHoverColor),
    font: styleFont(s?._sFont),
    effect: styleEffect(s?._sBorderStyle),
    effectColor: styleColor(s?._sBorderColor),
    effectHoverColor: styleColor(s?._sBorderHoverColor),
    upic: styleImage(upicRaw),
  };
  return style.color || style.font || style.effect || style.upic ? style : null;
}

/** A hover card style from a Cooltip record. GameBanana gives the background picture as `_sBackgroundImageFile` under
 *  `_sBackgroundImageBaseUrl`, or as `_sBackgroundImageUrl` written `url(...)`. Null when none of it is set. */
export function parseCardStyle(raw: unknown): GbCardStyle | null {
  const c = obj(raw);
  if (!c) return null;
  const file = str(c._sBackgroundImageFile), base = str(c._sBackgroundImageBaseUrl);
  const inUrl = /^url\(\s*(['"]?)(https:\/\/[^'"()\s]+)\1\s*\)$/i.exec(str(c._sBackgroundImageUrl)?.trim() ?? "")?.[2];
  const image = styleImage(file && base && /^[\w.-]+$/.test(file) ? `${base.replace(/\/+$/, "")}/${file}` : inUrl);
  const width = num(c._sBoxBorderSize);
  const borderStyle = str(c._sBoxBorderStyle)?.trim().toLowerCase() ?? null;
  const card: GbCardStyle = {
    font: styleFont(c._sFont),
    effect: styleEffect(c._sBorderStyle),
    effectColor: styleColor(c._sBorderColor),
    color: styleColor(c._sTextColor),
    background: styleColor(c._sBackgroundColor, true),
    image,
    borderWidth: Math.max(0, Math.min(8, Math.round(width ?? 0))),
    borderStyle: borderStyle && GB_BORDERS.has(borderStyle) ? borderStyle : null,
    borderColor: styleColor(c._sBoxBorderColor),
    link: styleColor(c._sLinkColor),
    linkHover: styleColor(c._sLinkHoverColor),
  };
  const bordered = card.borderWidth > 0 && !!card.borderStyle;
  return card.font || card.effect || card.color || card.background || card.image || bordered || card.link ? card : null;
}

/** GameBanana draws a Cubeatar when it has a speed and an HD avatar (`_aCubeatar: { Speed, SpinAxes: [x, y, z] }`). */
function parseCube(raw: unknown, hd: string | null): GbMember["cube"] {
  const c = obj(raw);
  const speed = num(c?.Speed);
  const axes = arr(c?.SpinAxes).slice(0, 3).map((v) => Math.max(-1, Math.min(1, num(v) ?? 0)));
  if (!hd || !speed || speed <= 0 || axes.length !== 3 || axes.every((v) => v === 0)) return null;
  return { src: hd, speed: Math.min(speed, 50), axes: axes as [number, number, number] };
}

const MEMBER_KEY = "gm.gb.members";
const MEMBER_TTL = 3 * DAY;
type KeptStats = Record<string, { p: number; s: number; at: number }>;
let keptStats: KeptStats | null = null;
function statsTable(): KeptStats {
  if (keptStats) return keptStats;
  keptStats = storeRead<KeptStats>(MEMBER_KEY)?.value ?? {};
  return keptStats;
}
function saveStats() {
  const table = statsTable();
  const ids = Object.keys(table);
  if (ids.length > 4000) for (const id of ids.sort((a, b) => table[a]!.at - table[b]!.at).slice(0, ids.length - 3000)) delete table[id];
  storeSet("local", MEMBER_KEY, table);
}

/** Points and subscriber counts for members, kept 3 days (Member/Multi, 50 a request). Missing ones are left out. */
export async function memberStats(ids: number[], signal?: AbortSignal): Promise<Map<number, GbMemberStats>> {
  const table = statsTable();
  const now = Date.now();
  const out = new Map<number, GbMemberStats>();
  const need: number[] = [];
  for (const id of new Set(ids.filter((i) => i > 0))) {
    const k = table[String(id)];
    if (k && now - k.at < MEMBER_TTL) out.set(id, { id, points: k.p, subs: k.s });
    else need.push(id);
  }
  for (let i = 0; i < need.length; i += 50) {
    try {
      const raw = obj(await getJson(`${GB}/Member/Multi?_csvRowIds=${need.slice(i, i + 50).join(",")}&_csvProperties=_idRow,_nPoints,_nSubscriberCount`, signal));
      for (const v of Object.values(raw ?? {})) {
        const o = obj(v);
        const id = num(o?._idRow);
        if (!o || id === null) continue;
        const s = { id, points: Math.max(0, num(o._nPoints) ?? 0), subs: Math.max(0, num(o._nSubscriberCount) ?? 0) };
        out.set(id, s);
        table[String(id)] = { p: s.points, s: s.subs, at: now };
      }
    } catch (e) {
      if (isAbort(e)) throw e;
      console.warn("GameBanana members:", e);
    }
  }
  if (need.length) saveStats();
  return out;
}

const thumbCache = new Map<number, string | null>();

/** A small picture per mod (Mod/Multi, 50 a request), for lists of mods that only have their link. Mods GameBanana
 *  doesn't answer for are left out. */
export async function modThumbs(ids: number[], signal?: AbortSignal): Promise<Map<number, string>> {
  const out = new Map<number, string>();
  const need: number[] = [];
  for (const id of new Set(ids.filter((i) => i > 0))) {
    if (!thumbCache.has(id)) need.push(id);
    const thumb = thumbCache.get(id);
    if (thumb) out.set(id, thumb);
  }
  for (let i = 0; i < need.length; i += 50) {
    try {
      const raw = await getJson(`${GB}/Mod/Multi?_csvRowIds=${need.slice(i, i + 50).join(",")}&_csvProperties=_idRow,_aPreviewMedia`, signal);
      for (const v of arr(raw)) {
        const o = obj(v);
        const id = num(o?._idRow);
        if (!o || id === null) continue;
        const url = imageAt(parseImages(o._aPreviewMedia)[0], 220) ?? null;
        thumbCache.set(id, url);
        if (url) out.set(id, url);
      }
    } catch (e) {
      if (isAbort(e)) throw e;
      console.warn("GameBanana pictures:", e);
    }
  }
  return out;
}

/** What Mod/Multi can send for a card (it refuses _bHasContentRatings, _aSubCategory, _aTags and _bWasFeatured). */
const CARD_PROPS = "_idRow,_sName,_sProfileUrl,_aPreviewMedia,_aSubmitter,_aGame,_aCategory,_aRootCategory,_aSuperCategory,_nLikeCount,_nViewCount,_nDownloadCount,_nPostCount,_tsDateAdded,_tsDateUpdated,_tsDateModified,_bIsNsfw,_sVersion";

/** Cards for mods picked by id (Mod/Multi, 50 a request), in the order asked: subscribed mods and other lists that
 *  only have ids. Mods GameBanana withholds or removed come back nameless and are left out. */
export async function modCards(ids: number[], signal?: AbortSignal): Promise<GbCard[]> {
  const want = [...new Set(ids.filter((i) => i > 0))];
  const raw: Json[] = [];
  for (let i = 0; i < want.length; i += 50) {
    const got = await getJson(`${GB}/Mod/Multi?_csvRowIds=${want.slice(i, i + 50).join(",")}&_csvProperties=${CARD_PROPS}`, signal);
    for (const v of arr(got)) { const o = obj(v); if (o && str(o._sName)) raw.push(o); }
  }
  // characters come from each game's own list
  const chars = new Map<number, GbCategoryRef[]>();
  for (const gid of new Set(raw.map((o) => num(obj(o._aGame)?._idRow)).filter((g): g is number => g !== null))) {
    chars.set(gid, await charsQuiet(charCatForGb(gid)));
  }
  const byId = new Map<number, GbCard>();
  for (const o of raw) {
    const c = parseCard(o, chars.get(num(obj(o._aGame)?._idRow) ?? -1) ?? []);
    if (c) byId.set(c.id, c);
  }
  return want.map((id) => byId.get(id)).filter((c): c is GbCard => !!c);
}

// ── a game's top mods ──

/** The spans GameBanana ranks a game's top mods over (Game/<id>/TopSubs), shortest first. */
export type GbTopPeriod = "today" | "week" | "month" | "3month" | "6month" | "year" | "alltime";
const TOP_PERIODS: readonly GbTopPeriod[] = ["today", "week", "month", "3month", "6month", "year", "alltime"];
/** A top mod and the span it tops: "today" is among the most liked mods added today. */
export interface GbTop { period: GbTopPeriod; card: GbCard }

const TOP_FRESH = 30 * 60_000;
const topKey = (gbGameId: number) => `gm.gb.top.${gbGameId}`;

/** A TopSubs record as a card. It has no views, dates or exact category: topMods fills those from Mod/Multi. */
function parseTop(raw: unknown): GbTop | null {
  const o = obj(raw);
  const id = num(o?._idRow), name = str(o?._sName), period = str(o?._sPeriod) as GbTopPeriod | null;
  if (!o || id === null || !name || o._sModelName !== "Mod" || !period || !TOP_PERIODS.includes(period)) return null;
  const big = https(str(o._sImageUrl)), small = https(str(o._sThumbnailUrl));
  const visibility = str(o._sInitialVisibility);
  const root = parseCategory(o._aRootCategory);
  return {
    period,
    card: {
      id, name, url: str(o._sProfileUrl) ?? `https://gamebanana.com/mods/${id}`,
      image: big || small ? { full: (big ?? small)!, s800: big ?? undefined, s220: small ?? undefined } : null,
      submitter: parseUser(o._aSubmitter), category: root, character: null,
      likes: num(o._nLikeCount) ?? 0, views: 0, downloads: null, added: 0, updated: 0,
      nsfw: visibility === "warn" || visibility === "hide", rated: visibility === "warn" || visibility === "hide" ? visibility : "show",
      version: null, comments: num(o._nPostCount) ?? 0,
      kind: kindOf({ name, root: root?.name ?? null, category: null, isCharacter: false }),
    },
  };
}

/** A game's top mods as last kept (up to a day old), to draw at once while topMods asks again. */
export function keptTopMods(gbGameId: number): GbTop[] | null {
  return storeGet<GbTop[]>("local", topKey(gbGameId), 86_400_000)?.filter((x) => x.card) ?? null;
}

/** A game's most liked mods added today, this week, this month and so on, three a span (Game/<id>/TopSubs), mods
 *  only. The cards come from Mod/Multi (TopSubs has no views, dates or exact category), with TopSubs' own fields
 *  when that fails, and the adult mark from either. Kept half an hour. */
export function topMods(gbGameId: number, signal?: AbortSignal): Promise<GbTop[]> {
  const kept = storeGet<GbTop[]>("local", topKey(gbGameId), TOP_FRESH);
  if (kept) return Promise.resolve(kept.filter((x) => x.card));
  return cached(`top:${gbGameId}`, TOP_FRESH, async () => {
    const tops = arr(await getJson(`${GB}/Game/${gbGameId}/TopSubs`, signal)).map(parseTop).filter((x): x is GbTop => !!x && !isBlocked(x.card.id));
    let full = new Map<number, GbCard>();
    try { full = new Map((await modCards(tops.map((x) => x.card.id), signal)).map((c) => [c.id, c])); } catch (e) {
      if (isAbort(e)) throw e;
      console.warn("GameBanana top mods:", e);
    }
    const out = tops.filter((x) => !isBlocked(x.card.id)).map((x): GbTop => {
      const c = full.get(x.card.id);
      return c ? { period: x.period, card: { ...c, nsfw: c.nsfw || x.card.nsfw, rated: x.card.rated, unsure: false } } : x;
    });
    storeSet("local", topKey(gbGameId), out);
    return out;
  });
}

/** A member's profile (Member/<id>/ProfilePage). */
export async function memberProfile(id: number, signal?: AbortSignal): Promise<GbMember | null> {
  if (!Number.isFinite(id) || id <= 0) return null;
  return cached(`member:${id}`, 10 * 60_000, async () => {
    const o = obj(await getJson(`${GB}/Member/${id}/ProfilePage`, signal));
    const name = str(o?._sName);
    if (!o || !name) return null;
    const core = obj(o._aCoreStats);
    const m: GbMember = {
      id, name,
      avatar: https(str(o._sHdAvatarUrl)) ?? https(str(o._sAvatarUrl)),
      url: str(o._sProfileUrl) ?? `https://gamebanana.com/members/${id}`,
      points: Math.max(0, num(o._nPoints) ?? num(core?._nPoints) ?? 0),
      subs: Math.max(0, num(o._nSubscriberCount) ?? num(core?._nCurrentSubscribers) ?? 0),
      rank: num(o._nPointsRank),
      title: str(o._sUserTitle),
      joined: num(o._tsJoinDate),
      submissions: num(core?._nCurrentSubmissions),
      style: parseNameStyle(o._aSubjectShaper, o._sUpicUrl),
      hoverAvatar: styleImage(o._sHdHovatarUrl) ?? styleImage(o._sHovatarUrl),
      online: typeof o._bIsOnline === "boolean" ? o._bIsOnline : null,
      status: (o._bIsOnline === true ? str(o._sOnlineTitle) : o._bIsOnline === false ? str(o._sOfflineTitle) : null)?.trim() || null,
      honorary: str(o._sHonoraryTitle)?.trim() || null,
      sig: styleImage(o._sSigUrl),
      cube: parseCube(o._aCubeatar, styleImage(o._sHdAvatarUrl)),
      card: parseCardStyle(o._aCooltip),
      about: arr(o._aBio).map(obj).flatMap((b) => {
        const q = str(b?._sTitle)?.trim(), a = str(b?._sValue)?.trim();
        return q && a ? [{ q: q.slice(0, 80), a: a.slice(0, 200) }] : [];
      }).slice(0, 20),
      support: profileSupport(o._aDonationMethods, o._aContactInfo),
    };
    statsTable()[String(id)] = { p: m.points, s: m.subs, at: Date.now() };
    saveStats();
    return m;
  });
}

/** The text of a member's Uberstyle (the stylesheet GameBanana puts on their profile), or null when they have none.
 *  Member/UiConfig names it for a page path. Its address on files.gamebanana.com redirects without CORS headers, so it
 *  is read from images.gamebanana.com, which serves the same file directly. Kept 30 minutes. */
export async function memberUberstyle(id: number, signal?: AbortSignal): Promise<string | null> {
  if (!Number.isFinite(id) || id <= 0) return null;
  return cached(`uber:${id}`, 30 * 60_000, async () => {
    const o = obj(await getJson(`${GB}/Member/UiConfig?_sUrl=${encodeURIComponent(`/members/${id}`)}`, signal));
    const url = styleImage(o?._sUberstyleUrl);
    if (!url || !/\.css(?:[?#]|$)/i.test(url)) return null;
    const direct = url.replace(/^https:\/\/files\.gamebanana\.com\//i, "https://images.gamebanana.com/");
    for (const u of direct === url ? [url] : [direct, url]) {
      try {
        const quiet = AbortSignal.timeout(20_000);
        const r = await fetch(u, { signal: signal ? AbortSignal.any([signal, quiet]) : quiet });
        if (!r.ok) continue;
        const text = await r.text();
        return text.length > 200_000 ? text.slice(0, 200_000) : text;
      } catch (e) {
        if (signal?.aborted) throw abortError();
        if (isAbort(e)) throw e;
      }
    }
    return null;
  });
}

/** Support pages linked in the descriptions of a member's six newest mods among `cards`, newest first, for
 *  pickSupport. The pages are read with modPage, so opening one of those mods next costs nothing. Kept 30 minutes. */
export async function describedSupport(memberId: number, cards: GbCard[], signal?: AbortSignal): Promise<Array<{ links: SupportLink[] }>> {
  const newest = cards.filter((c) => c.submitter?.id === memberId)
    .sort((a, b) => Math.max(b.added, b.updated) - Math.max(a.added, a.updated)).slice(0, 6);
  if (!newest.length) return [];
  return cached(`support:${memberId}`, 30 * 60_000, async () => {
    const pages = await Promise.allSettled(newest.map((c) => modPage(c.id, signal)));
    if (signal?.aborted) throw abortError();
    return pages.flatMap((p) => {
      const m = p.status === "fulfilled" ? p.value : null;
      return m ? [{ links: supportInHtml(m.descriptionHtml, { id: m.id, name: m.name }) }] : [];
    });
  });
}

/** A member name to compare: lower case, without spaces, dots, dashes or underscores ("Mr.Avgv" and "mravgv" match). */
const nameKey = (s: string) => s.toLowerCase().replace(/[\s._-]+/g, "");

/** A member's id from their name: the submitter of `modId` when it matches, else GameBanana's member search. */
export async function findMember(name: string, modId?: number | null, signal?: AbortSignal): Promise<GbUser | null> {
  const want = nameKey(name.trim());
  if (modId) {
    try {
      const m = await modPage(modId, signal);
      if (m?.submitter && (!want || nameKey(m.submitter.name) === want)) return m.submitter;
    } catch (e) { if (isAbort(e)) throw e; /* else try the search */ }
  }
  if (!want) return null;
  return (await memberSearch(name, signal)).find((u) => nameKey(u.name) === want) ?? null;
}

/** GameBanana's member search, best match first (one page, kept 30 minutes). */
function memberSearch(name: string, signal?: AbortSignal): Promise<GbUser[]> {
  return cached(`members:${nameKey(name)}`, 30 * 60_000, async () => {
    const o = obj(await getJson(`${GB}/Util/Search/Results?_sModelName=Member&_sOrder=best_match&_sSearchString=${encodeURIComponent(name.trim())}&_nPage=1`, signal));
    return arr(o?._aRecords).map((r) => parseUser(r)).filter((u): u is GbUser => !!u);
  });
}

function editDistance(a: string, b: string): number {
  let prev = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    const row = [i];
    for (let j = 1; j <= b.length; j++) row[j] = Math.min(prev[j]! + 1, row[j - 1]! + 1, prev[j - 1]! + (a[i - 1] === b[j - 1] ? 0 : 1));
    prev = row;
  }
  return prev[b.length]!;
}

/** Whether a search word is close to a creator's name: the name or one of its parts, the start of it ("haeze" for
 *  "Haezeker_"), part of a longer name, or a typo or two away ("haezekr"). Words under 3 letters never match. */
export function nameClose(word: string, name: string): boolean {
  const w = nameKey(word);
  if (w.length < 3) return false;
  const keys = [nameKey(name), ...name.toLowerCase().split(/[\s._-]+/).filter(Boolean)];
  return keys.some((k) => k === w
    || (w.length >= 4 && k.startsWith(w))
    || (w.length >= 5 && k.includes(w))
    || (k.length >= 5 && w.startsWith(k))
    || (w.length >= 5 && Math.abs(w.length - k.length) <= 2 && editDistance(w, k) <= (w.length >= 8 ? 2 : 1)));
}

const SCAN_PAGES = 8;

/** Mods a search finds by who made them, which GameBanana's own search ignores. "avgv" lists AVGV's mods; "burnice
 *  haezeker" lists Burnice mods by a creator named close to "haezeker". Members named like a word are looked up first
 *  and their mods matched against the other words. When that finds nothing and GameBanana's search for the whole text
 *  has no mod with every word, up to 8 pages of a search for the other words are read for mods by a close name.
 *  Empty when the search names no creator. `known`: the pages of the whole text somebody reads already. */
export async function modsByNamedCreator(q: Omit<ListQuery, "page" | "submitterId"> & { search: string }, known?: Promise<GbCard[]>): Promise<GbCard[]> {
  const words = q.search.trim().split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  const { signal } = q;
  const quiet = async <T,>(p: Promise<T>, none: T) => { try { return await p; } catch (e) { if (isAbort(e)) throw e; return none; } };
  const multi = words.length >= 2 && words.length <= 4;
  const without = (i: number) => words.filter((_, j) => j !== i).join(" ");

  const cands: { id: number; rest: string }[] = [];
  const add = (id: number, rest: string) => { if (!cands.some((c) => c.id === id)) cands.push({ id, rest }); };
  const whole = (await quiet(memberSearch(q.search, signal), [])).find((u) => nameKey(u.name) === nameKey(q.search));
  if (whole) add(whole.id, "");
  if (multi) {
    const each = await Promise.all(words.map((w) => quiet(memberSearch(w, signal), [])));
    each.forEach((users, i) => users.filter((u) => nameClose(words[i]!, u.name)).slice(0, 2).forEach((u) => add(u.id, without(i))));
  }
  const lists = await Promise.all(cands.slice(0, 6).map((c) => quiet(listByCreators([c.id], { ...q, search: c.rest }).then((r) => r.items), [])));
  let out = lists.flat();

  // GameBanana's search drops words it can't place ("burnice haezeker" lists every Burnice mod), so the scan runs
  // when no mod on its first pages has every word
  if (!out.length && multi) {
    const plain = known ? await known : (await quiet(listMods({ ...q, page: 1 }), null))?.items;
    const byName = (plain ?? []).filter((c) => cardHasWords(c, words) && c.submitter && words.some((w) => nameClose(w, c.submitter!.name)));
    if (byName.length) out = byName;
    else if (plain && !plain.some((c) => cardHasWords(c, words))) {
      // best match finds an older mod sooner than newest-first; the week and month lists keep their window
      const scan = { ...q, sort: q.sort && WINDOW_DAYS[q.sort] ? q.sort : "popular" as const };
      const found = await Promise.all(words.map(async (w, i) => {
        const pick = (r: ListResult | null) => (r?.items ?? []).filter((c) => c.submitter && nameClose(w, c.submitter.name));
        const first = await quiet(listMods({ ...scan, search: without(i), page: 1 }), null);
        if (!first || first.complete) return pick(first);
        const pages = Math.min(SCAN_PAGES, Math.ceil(first.total / Math.max(1, first.items.length)));
        const rest = await Promise.all(Array.from({ length: pages - 1 }, (_, k) => quiet(listMods({ ...scan, search: without(i), page: k + 2 }), null)));
        return [first, ...rest].flatMap(pick);
      }));
      out = found.flat().sort(SORT_CMP[q.sort ?? "popular"] ?? ((a, b) => attention(b) - attention(a)));
    }
  }
  const seen = new Set<number>();
  return out.filter((c) => (seen.has(c.id) ? false : (seen.add(c.id), true)));
}

/** The best matches of a search with the mods that have every typed word first: in their name, then with who it is and who made it counted
 *  in. GameBanana's own order can put the mod named exactly that behind twenty that lack a word. */
export function wordsFirst(list: GbCard[], search: string): GbCard[] {
  const here = currentGame(), ways = spellings(search, here?.id ?? null);
  const rank = (c: GbCard) => (saysAll(c.name, ways) ? 0 : saysAll(`${c.name} ${c.character ?? c.category?.name ?? ""} ${c.submitter?.name ?? ""}`, ways) ? 1 : 2);
  const at = new Map(list.map((c) => [c, rank(c)]));
  return [...list].sort((a, b) => at.get(a)! - at.get(b)!);
}

/** Whether a mod's name, character, category or creator has every word (lower case). */
export const cardHasWords = (c: GbCard, words: string[]) => {
  const hay = `${c.name} ${c.character ?? ""} ${c.category?.name ?? ""} ${c.submitter?.name ?? ""}`.toLowerCase();
  return words.every((w) => hay.includes(w.toLowerCase()));
};

// ── the Trending filter ──
//
// Trending shows about the top fifth of each type of a game's mods, judged for their age. Measured on the 1,600 newest mods
// of zzz, gi, hsr and ww (November 2026):
//
//   A       attention = likes + views / 100 + comments / 2           (views and comments in like-sized units)
//   shape   how much of its attention a mod has at `age` days: a third in the first day, about 70% after a week, all
//           of it by three weeks, then a slow climb for years:
//           (0.7 (1 - e^(-age / 0.9)) + 0.3 (1 - e^(-age / 14))) * sqrt(1 + age / 365)
//   r       A / shape, the attention a mod is on track for
//   bar     the 80th percentile of r over the game's outfits aged 3 to 60 days among its newest 200 mods (kept a
//           day); `median` is the 50th. Other types (tools, UI ...) are measured among their own kind
//   T       the creator's record: the median r of their mods in this game aged 3 days or more (kept 3 days). A creator
//           with fewer than two here takes their best record from another game the app has measured, in units of
//           that game's bar (top fifth in zzz counts as top fifth in ww); with none anywhere, the game's median. At
//           most 1.5 bar, so a big name can't carry a mod nobody liked
//   est     (A + 0.25 T) / (shape + 0.25), times 1.2 when GameBanana featured it
//
// A mod passes when est >= bar. Early on the record carries most of the weight: a new mod by a creator whose mods
// usually land in the top fifth shows within the hour, one by a creator whose mods don't (none above 100 likes in
// zzz, say) waits until its own numbers say otherwise. After a month the record is worth a fifth. Each type is
// judged against its own bar (outfits against outfits, UI against UI), and mods by creators the user prioritized
// always pass. About 20% of outfits pass in each game measured.

/** est / bar: a mod passes at 1 or more. */
export const HQ_PASS = 1;

export interface HqBar { bar: number; median: number }
const HQ_DEFAULT: HqBar = { bar: 300, median: 120 };
const HQ_K = 0.25;

/** How much of its attention a mod has at `age` days (see above). */
export function hqShape(age: number): number {
  const a = Math.max(0, age);
  return (0.7 * (1 - Math.exp(-a / 0.9)) + 0.3 * (1 - Math.exp(-a / 14))) * Math.sqrt(1 + a / 365);
}
const ageDays = (c: Pick<GbCard, "added">, now: number) => Math.max(0, now - c.added) / 86400;
const pct = (xs: number[], p: number) => { const s = [...xs].sort((a, b) => a - b); return s[Math.min(s.length - 1, Math.floor(p * s.length))]!; };

/** The attention a mod is on track for (r above). `now` in unix seconds. */
export function hqOnTrack(c: Pick<GbCard, "likes" | "views" | "comments" | "added">, now = Date.now() / 1000): number {
  return attention(c) / Math.max(0.05, hqShape(ageDays(c, now)));
}

/** A mod's Trending score, est / bar (it passes at HQ_PASS). `record` is the creator's record (T), null when not
 *  known. `now` in unix seconds. */
export function hqScore(c: Pick<GbCard, "likes" | "views" | "comments" | "added" | "featured">, bar: HqBar, record: number | null | undefined, now = Date.now() / 1000): number {
  const s = hqShape(ageDays(c, now));
  const T = Math.min(record ?? bar.median, bar.bar * 1.5);
  const est = ((attention(c) + HQ_K * T) / (s + HQ_K)) * (c.featured ? 1.2 : 1);
  return est / Math.max(1, bar.bar);
}

/** The game's top category that holds a type of mod: Skins (the character one when there are several) for outfits,
 *  recolors and weapons, Other/Misc for tools, UI for UI. Null when the game has none or the type spans several. */
export function kindCategory(kind: GbKind | null | undefined, cats: GbCategoryRef[]): number | null {
  if (!kind || kind === "other") return null;
  const find = (re: RegExp, not?: RegExp) => cats.filter((c) => re.test(c.name) && !(not && not.test(c.name)));
  if (kind === "ui") return find(/^\s*ui\s*$/i)[0]?.id ?? null;
  if (kind === "tool") return find(/other|misc/i)[0]?.id ?? null;
  const skins = find(/skin/i, /bangboo|npc|weapon/i);
  return (skins.find((c) => /character/i.test(c.name)) ?? skins[0])?.id ?? null;
}

/** The game's bar and median for a type of mod (see above; outfits unless another type is given), kept a day. Each
 *  type is measured among its own kind, from its top category's newest 200 mods; a type with too few mods to measure
 *  uses the outfits' bar. */
export async function hqBar(gbGameId: number, signal?: AbortSignal, kind: GbKind = "outfit"): Promise<HqBar> {
  const key = `gm.gb.hqbar.${gbGameId}${kind === "outfit" ? "" : `.${kind}`}`;
  const kept = storeGet<HqBar>("local", key, DAY);
  if (kept && kept.bar > 0 && kept.median > 0) return kept;
  return cached(`hqbar:${gbGameId}:${kind}`, DAY, async () => {
    const now = Date.now() / 1000;
    const categoryId = kind === "outfit" ? null : kindCategory(kind, await categories(gbGameId));
    const cards: GbCard[] = [];
    try {
      for (let p = 1; p <= 4; p++) {
        const r = await rawPage({ gbGameId, categoryId, page: p, perPage: 50, signal }, "newest", p);
        cards.push(...r.items);
        if (r.complete) break;
      }
    } catch (e) {
      // offline or GameBanana down: this game's last bar, however old, beats a guess sized for another game
      const old = storeRead<HqBar>(key)?.value;
      if (!isAbort(e) && old && old.bar > 0 && old.median > 0) return old;
      throw e;
    }
    const onTrack = (keep: (c: GbCard, age: number) => boolean) => cards.filter((c) => keep(c, ageDays(c, now))).map((c) => hqOnTrack(c, now));
    let pool = onTrack((c, a) => c.kind === kind && a >= 3 && a <= 60);
    if (pool.length < 25) pool = onTrack((c, a) => c.kind === kind && a >= 3);
    if (kind !== "outfit" && pool.length < 10) return hqBar(gbGameId, signal, "outfit");
    if (pool.length < 25) pool = onTrack((_, a) => a >= 3);
    const b: HqBar = pool.length >= 8 ? { bar: Math.max(1, pct(pool, 0.8)), median: Math.max(1, pct(pool, 0.5)) } : HQ_DEFAULT;
    storeSet("local", key, b);
    return b;
  });
}

const RECORD_KEY = "gm.gb.records";
export type Records = Record<string, { r: number | null; at: number }>;
let recordsKept: Records | null = null;
const recordTable = (): Records => (recordsKept ??= storeRead<Records>(RECORD_KEY)?.value ?? {});
let recordsDue = 0;
/** One write of the whole table a second after the last record, not one per creator: a Browse page looks up a dozen. */
function saveRecords() {
  window.clearTimeout(recordsDue);
  recordsDue = window.setTimeout(() => {
    const table = recordTable();
    const keys = Object.keys(table);
    if (keys.length > 3000) for (const old of keys.sort((a, b) => table[a]!.at - table[b]!.at).slice(0, keys.length - 2500)) delete table[old];
    storeSet("local", RECORD_KEY, table);
  }, 1000);
}

/** A creator's record in one game (T above): null when they have fewer than two mods there aged 3 days or more. */
export async function creatorRecord(gbGameId: number, memberId: number, signal?: AbortSignal): Promise<number | null> {
  const k = `${gbGameId}:${memberId}`;
  const hit = recordTable()[k];
  if (hit && Date.now() - hit.at < MEMBER_TTL) return hit.r;
  return cached(`record:${k}`, MIN5, async () => {
    const r = await rawPage({ gbGameId, submitterId: memberId, page: 1, perPage: 50, signal }, "newest", 1);
    const now = Date.now() / 1000;
    const xs = r.items.filter((c) => ageDays(c, now) >= 3).map((c) => hqOnTrack(c, now));
    const v = xs.length >= 2 ? pct(xs, 0.5) : null;
    recordTable()[k] = { r: v, at: Date.now() };
    saveRecords();
    return v;
  });
}

/** A creator's kept record in one game: undefined when it isn't kept or is older than MEMBER_TTL. */
function keptRecord(gbGameId: number, memberId: number): number | null | undefined {
  const hit = recordTable()[`${gbGameId}:${memberId}`];
  return hit && Date.now() - hit.at < MEMBER_TTL ? hit.r : undefined;
}

/** A creator's best record in the other games, in units of each game's bar, times this game's bar. `records` is the
 *  record table ("game:member" to record), `barOf` a game's last measured bar. Null when no other game knows them. */
export function borrowedRecord(records: Records, barOf: (gbGameId: number) => number | null, gbGameId: number, memberId: number, bar: number): number | null {
  let best: number | null = null;
  for (const [k, v] of Object.entries(records)) {
    const [g, m] = k.split(":").map(Number);
    if (m !== memberId || g === gbGameId || v.r == null) continue;
    const other = barOf(g!);
    if (!other || other <= 0) continue;
    const r = (v.r / other) * bar;
    if (best === null || r > best) best = r;
  }
  return best;
}
const keptBar = (gbGameId: number) => storeRead<HqBar>(`gm.gb.hqbar.${gbGameId}`)?.value.bar ?? null;

/** The cards that pass Trending, in the same order: every type, each judged against its own type's bar, or only
 *  `kind` when one is picked. `prio`: member ids whose mods always pass. */
export async function filterHq(cards: GbCard[], gbGameId: number, prio: Set<number>, signal?: AbortSignal, kind?: GbKind | null): Promise<GbCard[]> {
  const typed = kind ? cards.filter((c) => (c.kind ?? "outfit") === kind) : cards;
  if (!typed.length) return typed;
  // the outfits' bar always, for scaling records borrowed from other games
  const kinds = [...new Set<GbKind>(["outfit", ...typed.map((c) => c.kind ?? "outfit")])];
  const bars = new Map(await Promise.all(kinds.map(async (k) =>
    [k, await hqBar(gbGameId, signal, k).catch((e) => { if (isAbort(e)) throw e; return HQ_DEFAULT; })] as const)));
  const barOf = (c: GbCard) => bars.get(c.kind ?? "outfit") ?? HQ_DEFAULT;
  const now = Date.now() / 1000;
  // the record decides only young mods, so it's needed only where it could change the answer. Kept records cost
  // nothing; at most 16 more creators are looked up a call
  const undecided = (c: GbCard) => { const b = barOf(c); return hqScore(c, b, 0, now) < HQ_PASS && hqScore(c, b, b.bar * 3, now) >= HQ_PASS; };
  const ids = [...new Set(typed.filter((c) => c.submitter && !prio.has(c.submitter.id) && undecided(c)).map((c) => c.submitter!.id))];
  const rec = new Map<number, number | null>();
  const look: number[] = [];
  for (const id of ids) { const k = keptRecord(gbGameId, id); if (k === undefined) look.push(id); else rec.set(id, k); }
  await Promise.all(look.slice(0, 16).map(async (id) => {
    try { rec.set(id, await creatorRecord(gbGameId, id, signal)); } catch (e) { if (isAbort(e)) throw e; }
  }));
  // a creator new to this game (or not looked up yet) is judged by how they do in the other games
  const table = recordTable();
  for (const id of ids) {
    if (rec.get(id) != null) continue;
    const b = borrowedRecord(table, keptBar, gbGameId, id, (bars.get("outfit") ?? HQ_DEFAULT).bar);
    if (b != null) rec.set(id, b);
  }
  return typed.filter((c) => (c.submitter && prio.has(c.submitter.id)) || hqScore(c, barOf(c), c.submitter ? rec.get(c.submitter.id) : null, now) >= HQ_PASS);
}

// ── updates ──

type PageFile = Pick<GbFile, "id" | "added" | "archived"> & Partial<GbFile>;
interface RemoteFiles { at: number; files: PageFile[] }
const remoteFiles = new Map<number, RemoteFiles>();

type HadFile = Pick<ModEntry, "source" | "installedAt"> & { sizeBytes?: number };
/** A page's files without the ones that another mod here has: they are in already, beside this one. */
const notIn = <F extends PageFile>(mods: ModEntry[], mod: ModEntry, files: F[]): F[] => {
  const others = new Set(mods.filter((m) => m.id !== mod.id && m.source?.modId === mod.source?.modId).map((m) => m.source!.fileId));
  return files.filter((f) => f.id === mod.source?.fileId || !others.has(f.id));
};

/** True when the page has a file that takes the place of the installed one (`updateOf`). */
export function hasNewerFile(mod: HadFile, files: PageFile[]): boolean { return updateOf(mod, files) !== null; }

/** Files posted after the installed copy: more than a minute, and while the installed file is still on the page more than a day, as
 *  those are its other looks. No archived ones, no Blender or other source file. */
function newerFiles(mod: HadFile, files: GbFile[]): GbFile[] {
  const base = mod.source?.remoteUpdated || mod.installedAt || 0;
  const still = files.some((f) => !f.archived && f.id === mod.source?.fileId);
  return files.filter((f) => !f.archived && f.id !== mod.source?.fileId && sameEdition(mod.source, f.name) && f.added > base + (still ? BATCH : 60) && !isSourceFile(f));
}

/** Its author says it goes into the mod that is there. */
const INTO_MOD = /\b(over ?(writ|rid)(e|es|ing)|just a patch|(mod|files?) required|you need (the )?(base|main|original|first)|with the (first|main|other) (file|mod|one)|(in|into|inside|over) (the |your )?((folder of (the |your )?mod)|(mod('?s)? folder)))\b/i;
/** The same mod by its file's name, whatever its version. */
const sameName = (a: string, b: string) => { const n = (x: string) => fileStem(says({ name: x, description: "" })); return n(a) !== "" && n(a) === n(b); };
/** A file that only adds to the mod that is in or repairs it (icons, a weapon, an .ini, a fix) instead of taking its place. `whole`: the
 *  size of the mod it would replace. */
function isPart(f: GbFile, had: string | null, whole: number): boolean {
  const name = says({ name: f.name, description: "" }), start = f.description.replace(/^\W*((standalone|only|just|the) )?/i, "").replace(/^.*\bupdated?\b.*$/is, "");
  if (BESIDE.test(name) || LOADER.test(f.name) || LEANS.test(f.description)) return true;
  if (had && sameName(had, f.name)) return false;
  if (had && ALONG.some((w) => (w.test(name) || w.exec(start)?.index === 0) && !new RegExp(w.source.replace(/\\b/g, ""), "i").test(had))) return true;
  const smaller = f.size > 0 ? whole / f.size : 0;
  if (smaller >= 2 && INTO_MOD.test(f.description)) return true;
  return !/\bmain\b/i.test(says(f)) && (smaller >= 20 || (smaller >= 8 && EXTRA.test(says(f))));
}

/** The file that takes the place of an installed one, or null: the page's newer files without the ones that are only a part, and of these
 *  the one named most like it, so "Coat Blue v2" follows "Coat Blue" and not "Coat Red v2". The file the main button takes has none by
 *  itself, however many add-ons came after it. */
function updateOf(mod: HadFile, page: PageFile[]): GbFile | null {
  const files = page.map((f) => ({ name: "", description: "", size: 0, downloads: 0, md5: null, downloadUrl: "", analysis: null, ...f }));
  const had = files.find((f) => f.id === mod.source?.fileId), name = mod.source?.fileName ?? null;
  if (had && !had.archived && installOrder({ files })[0] === had) return null;
  // the size of an installed file that is gone from the page: about a third of what it unpacked to
  const whole = (had && !had.archived && had.size) || (mod.sizeBytes ?? 0) / 3 || Math.max(0, ...files.filter((f) => !f.archived && !isSourceFile(f)).map((f) => f.size));
  const newer = newerFiles(mod, files).filter((f) => !isPart(f, name, whole));
  if (!name || newer.length < 2) return newer[0] ?? null;
  const words = (n: string) => new Set(says({ name: n, description: "" }).toLowerCase().split(/[^\p{L}\p{N}]+/u).filter((w) => w && !/^v?\d+[a-z]?$/.test(w)));
  const want = words(name);
  const like = (f: GbFile) => { const w = words(f.name); return (2 * [...w].filter((x) => want.has(x)).length) / Math.max(1, w.size + want.size); };
  const top = Math.max(...newer.map(like));
  return mainFile(top >= 0.5 ? newer.filter((f) => like(f) === top) : newer);
}

/** The file the update check found for a mod (`added` in seconds), as GameBanana listed it when last asked
 *  this session (`at`, in ms). Null when this session hasn't asked about the mod or it has no newer file. */
export function newerFile(mod: ModEntry): { name: string | null; added: number; at: number } | null {
  const c = mod.source ? remoteFiles.get(mod.source.modId) : undefined;
  if (!c) return null;
  const best = updateOf(mod, c.files);
  return best ? { name: best.name || null, added: best.added, at: c.at } : null;
}

/** When GameBanana was last asked about any of these mods' files this session (ms), or null. */
export function updatesAskedAt(mods: ModEntry[]): number | null {
  let at: number | null = null;
  for (const m of mods) {
    const c = m.source ? remoteFiles.get(m.source.modId) : undefined;
    if (c && (at === null || c.at > at)) at = c.at;
  }
  return at;
}

/** A mod the update check can ask GameBanana about: it came from a mod page there. */
export const updatable = (m: ModEntry) => m.source?.site === "gamebanana" && (m.source.modId ?? 0) > 0;

/** What an update check found. `ids`: library ids of mods with a newer file on GameBanana than the one installed.
 *  `tracked`: how many of the mods came from GameBanana. `failed`: how many of those GameBanana didn't answer for
 *  (offline, a timeout, a busy server), with `error` the first reason; they keep the flag they had. */
export interface UpdateCheck { ids: string[]; tracked: number; failed: number; error: unknown }

/** Ask GameBanana which of these mods have a newer file. Doesn't throw: what GameBanana didn't answer is counted. */
/** The key the mod update check's progress goes under (lib/progress.ts). */
export const UPDATE_CHECK = "gb_update_check";

export async function lookForUpdates(mods: ModEntry[]): Promise<UpdateCheck> {
  const tracked = mods.filter(updatable);
  const now = Date.now();
  const need = [...new Set(tracked.map((m) => m.source!.modId))].filter((id) => { const c = remoteFiles.get(id); return !c || now - c.at > 3_600_000; });
  const missed = new Set<number>();
  let error: unknown = null;
  // the Check for updates buttons fill as the batches come back (useProgress(UPDATE_CHECK))
  const job = need.length > 50 ? localJob(UPDATE_CHECK) : null;
  try {
    for (let i = 0; i < need.length; i += 50) {
      const batch = need.slice(i, i + 50);
      try {
        const raw = await getJson(`${GB}/Mod/Multi?_csvRowIds=${batch.join(",")}&_csvProperties=_idRow,_tsDateUpdated,_aFiles`);
        for (const r of arr(raw)) {
          const o = obj(r);
          const id = num(o?._idRow);
          if (!o || id === null) continue;
          const files = arr(o._aFiles).map((f) => parseFile(f, false)).filter((f): f is GbFile => !!f);
          remoteFiles.set(id, { at: now, files });
        }
      } catch (e) {
        console.warn("GameBanana update check:", e);
        error ??= e;
        for (const id of batch) missed.add(id);
      }
      job?.step(i + batch.length, need.length);
    }
  } finally { job?.end(); }
  // A mod GameBanana didn't answer for keeps the flag it had.
  const ids = tracked.filter((m) => { const c = remoteFiles.get(m.source!.modId); return c && !missed.has(m.source!.modId) ? hasNewerFile(m, notIn(mods, m, c.files)) : !!m.updateAvailable; }).map((m) => m.id);
  return { ids, tracked: tracked.length, failed: tracked.filter((m) => missed.has(m.source!.modId)).length, error };
}

/** How big files of mod pages are to download, by file id. Without the ones no page has any more, and without all when GameBanana doesn't
 *  answer: then nobody knows. */
export async function downloadSizes(modIds: number[], signal?: AbortSignal): Promise<Map<number, number>> {
  const out = new Map<number, number>(), ids = [...new Set(modIds)];
  for (let i = 0; i < ids.length; i += 50) {
    const raw = await getJson(`${GB}/Mod/Multi?_csvRowIds=${ids.slice(i, i + 50).join(",")}&_csvProperties=_idRow,_aFiles`, signal);
    for (const f of arr(raw).flatMap((r) => arr(obj(r)?._aFiles)).map((f) => parseFile(f, false))) if (f && f.size > 0) out.set(f.id, f.size);
  }
  return out;
}

/** What these mods are to download together: several of one file come with one download. 0 when it isn't known for all of them. */
export function downloadTotal(mods: Array<{ fileId: number | null }>, sizes: ReadonlyMap<number, number>): number {
  const all = [...new Set(mods.map((m) => m.fileId))].map((id) => (id === null ? undefined : sizes.get(id)));
  return all.every((n) => n !== undefined) ? all.reduce<number>((s, n) => s + n!, 0) : 0;
}

// ── queueing ──

/** The request queueModFile sends (exported for tests and the demo). `alternates`: the mod's other files, tried in
 *  turn when `file` has no mod in it. `then`: the ones that go over it once it is in. `swap`: see `queueModFile`. */
export function buildRequest(game: GameId, mod: GbMod, file: GbFile, replaces?: string, alternates: GbFile[] = [], then: GbFile[] = [], swap = false): QueueRequest {
  const first = mod.images[0] ?? mod.image;
  const says = `${file.description}\n${pageText(mod.descriptionHtml ?? "")}`;
  const alt = (f: GbFile) => ({ fileId: f.id, url: f.downloadUrl, fileName: f.name, size: f.size, md5: f.md5, added: f.added || null });
  return {
    game, gbModId: mod.id, fileId: file.id, url: file.downloadUrl, fileName: file.name, size: file.size, md5: file.md5,
    alternates: alternates.filter((f) => f.id !== file.id && !f.flagged).slice(0, MAX_ALTERNATES).map(alt),
    // most go into the mod. One that draws by itself (a texture of the hair) stands beside it, under a name of its own
    then: then.map((f) => ({ ...alt(f), name: t("{name} (fix)", { name: mod.name }) })),
    main: alternates.length || replaces ? null : overMain(mod, file, alt),
    swap: swap && !!replaces,
    thumb: imageAt(first, 220) ?? null,
    meta: {
      name: mod.name,
      character: mod.character,
      category: mod.category?.name ?? null,
      source: { site: "gamebanana", modId: mod.id, fileId: file.id, url: `https://gamebanana.com/mods/${mod.id}`, submitter: mod.submitter?.name ?? null, fileName: file.name, remoteUpdated: file.added || null },
      version: mod.version,
      nsfw: isAdult(mod),
      previewUrl: first ? (first.s530 ?? first.full) : null,
      replaces: replaces ?? null,
      needs: mod.needs ?? [],
      others: mod.files.some((f) => !f.archived && f.id !== file.id && f.size >= INIS_MAX),
      says: says.trim().slice(0, 12_000),
      intoOther: INTO_OTHER.test(says),
      passwords: passwordsIn(`${file.description}\n${mod.descriptionHtml ?? ""}`),
    },
  };
}

/** The page's main file, for one the player picked beside it. */
function overMain<T>(mod: GbMod, file: GbFile, alt: (f: GbFile) => T): T | null {
  const main = installOrder(mod)[0];
  return main && main.id !== file.id && !main.flagged && !isSourceFile(main) ? alt(main) : null;
}

/** An archive with only an ini or two stays under this, also with a picture beside them. On a page without a bigger file
 *  there is no main one to install first. */
const INIS_MAX = 300_000;

/** The request for one of the files a mod is split over (`fileSet`), named "Mod (1/2)". */
function partRequest(game: GameId, mod: GbMod, file: GbFile, set: GbFile[]): QueueRequest {
  const r = buildRequest(game, mod, file);
  return { ...r, meta: { ...r.meta, name: `${mod.name} (${set.indexOf(file) + 1}/${set.length})` } };
}

const compact = (s: string) => s.toLowerCase().normalize("NFKC").replace(/[^\p{L}\p{N}]+/gu, "");

/** What one file of a page is called once it is in. A title that names what is in the other files too ("Dracaene | Whale Gold Maid &
 *  Tide Pearl Shield", with the shield in a file of its own) keeps only this file's part. `beside`: another file of the page is here or
 *  on its way, so the name has to say which one this is. */
export function fileTitle(mod: Pick<GbMod, "name" | "files">, file: Pick<GbFile, "id" | "name" | "description">, beside = false): string {
  const others = mod.files.filter((f) => f.id !== file.id && !f.archived && !isSourceFile(f));
  if (!others.length) return mod.name;
  const mine = compact(says(file)), theirs = others.map((f) => compact(says(f)));
  const segs = mod.name.split(/\s*[|&+,;/•·()[\]]\s*|\s+[-–—]\s+|\s+(?:and|with)\s+/i).map((s) => s.trim()).filter((s) => compact(s).length > 3);
  const here = (s: string) => mine.includes(compact(s)), there = (s: string) => theirs.some((x) => x.includes(compact(s)));
  const own = segs.filter((s) => here(s) && !there(s)), foreign = segs.filter((s) => !here(s) && there(s));
  if (own.length && foreign.length) {
    const head = segs[0]!;
    return own.includes(head) || foreign.includes(head) ? own.join(" & ") : `${head} | ${own.join(" & ")}`;
  }
  if (!beside) return mod.name;
  const of = (f: Pick<GbFile, "name">) => words(says({ name: f.name, description: "" })), title = new Set(words(mod.name)), rest = others.map((f) => new Set(of(f)));
  const said = of(file).filter((w) => !/^(v?\d+[a-z]?|v|nsfw|sfw|mod|zip)$/.test(w) && !title.has(w) && !rest.every((r) => r.has(w))).join(" ");
  return `${mod.name} (${(said || file.name.replace(/(_[0-9a-f]{5})?\.\w+$/i, "")).slice(0, 40).trim()})`;
}

/** Another file of the page is in Mods or on its way there. */
async function besideAnother(game: GameId, mod: GbMod, file: GbFile): Promise<boolean> {
  if (mod.files.length < 2) return false;
  const going = (await queue.get()).items.some((i) => i.req.game === game && i.req.gbModId === mod.id && i.req.fileId !== file.id && !["done", "failed", "cancelled"].includes(i.state));
  return going || (await library.list(game)).some((m) => m.source?.modId === mod.id && m.source.fileId !== file.id);
}

/** Queue one file of a mod for download and install. `replaces`: library id of the mod it updates. `picked`: the
 *  file came from bestFile, so the mod's other files are tried when it has no mod in it, but never in the place of a mod that is here. A file
 *  the user picked from the list is never swapped for another. `was`: the file of the copy that was here, for a page with editions. `swap`: the player
 *  put this file in the place of the one `replaces` has, which is no update: the message says so, with Undo. */
export async function queueModFile(game: GameId, mod: GbMod, file: GbFile, replaces?: string, picked = false, was?: string | null, swap = false): Promise<QueueItem | null> {
  if (file.flagged) throw new SeePage(mod.files.some((f) => !f.archived && !f.flagged) ? t("GameBanana's virus scan found something in {file}, so gachamod doesn't install it. Pick another file on the mod's page", { file: file.name })
    : t("GameBanana's virus scan found something in {file}, so gachamod doesn't install it", { file: file.name }));
  const kept = await keptAlready(game, mod.id);
  if (kept) return kept;
  // from here on it is the file somebody picked: another edition never goes in instead
  if (picked && hasEditions(mod.id)) {
    file = await rightEdition(mod, file, replaces ? (await library.list(game)).find((m) => m.id === replaces)?.source?.fileName : was);
    picked = false;
  }
  const set = picked && !replaces ? fileSet(mod, file) : [file];
  const req = set.length > 1 ? partRequest(game, mod, file, set) : buildRequest(game, mod, file, replaces, picked && !replaces ? installOrder(mod) : [], picked ? patchesFor(mod, file) : [], swap);
  if (set.length === 1 && !replaces) req.meta = { ...req.meta, name: fileTitle(mod, file, await besideAnother(game, mod, file).catch(() => false)) };
  const item = await queue.add(req);
  // a page that splits its mod over numbered files: one click takes them all. What several pages share is taken once
  if (set.length > 1) {
    const stem = (n: string) => says({ name: n, description: "" }).replace(/\bv?\d+\b/gi, "").trim().toLowerCase();
    const have = new Set((await library.list(game)).map((m) => stem(m.source?.fileName ?? "")));
    for (const f of set) if (f !== file && !f.flagged && !(PREREQUISITE.test(f.description) && have.has(stem(f.name)))) await queue.add(partRequest(game, mod, f, set));
  }
  const looks = picked && !replaces && set.length === 1 ? otherLooks(game, mod, file) : [];
  for (const l of looks) await queueLook(game, mod, l.look, l.file);
  if (picked && !replaces && set.length === 1 && !looks.length && filesToPick(mod) > 1) pickedOf.set(mod.id, filesToPick(mod)); else pickedOf.delete(mod.id);
  noteUsage("download queued", { game, kind: replaces ? "update" : "new" });
  doneHint("install");
  queuedFor(game);
  return item;
}

/** The files of a page that are other pieces of the same thing (an outfit and its shield, a body and its hair), for a button that takes them
 *  all with `file`: ones with models of their own, that share next to none with it nor with each other. By the lists GameBanana makes of
 *  the archives. Held against what the .inis of 3,682 real pairs change: of 332 it picks, 31 are versions of `file`, and not every page's
 *  pieces are wanted together (one sword over each of five others), so it is only ever offered. */
export async function piecesOf(game: GameId, mod: GbMod, file: GbFile, signal?: AbortSignal): Promise<GbFile[]> {
  const looks = new Set(otherLooks(game, mod, file).map((l) => l.file.id));
  const others = installOrder(mod).filter((f) => f !== file && !f.flagged && !looks.has(f.id) && !isSourceFile(f) && !BESIDE.test(says(f)) && !LOADER.test(f.name));
  if (!others.length || others.length >= MAX_LISTED || fileSet(mod, file).length > 1) return [];
  const lists = await listed([file, ...others], signal), of = (f: GbFile, what: RegExp) => [...lists.get(f.id) ?? []].filter((n) => what.test(n));
  const apart = (a: GbFile, b: GbFile) => {
    const x = of(a, MODELS), y = new Set(of(b, MODELS)), both = x.filter((n) => y.has(n));
    return both.length < .2 * Math.min(x.length, y.size) && !both.some((n) => MESH.test(n));
  };
  const set = [file];
  for (const f of of(file, MESH).length ? others : []) if (of(f, MESH).length && set.every((s) => apart(s, f))) set.push(f);
  return set.slice(1);
}

/** Queue every one of these files of a page, each as a mod of its own. */
export async function queuePieces(game: GameId, mod: GbMod, files: GbFile[]): Promise<void> {
  for (const f of files) await queueModFile(game, mod, f);
}

/** A tool's file that belongs in Mods: some libraries are listed as tools (KatJiggerPhysic). It brings an .ini for the loader and no
 *  program. With a script in it, only a small one with shaders is meant: the others are for making mods. */
export function goesInMods(names: Set<string> | null): boolean {
  const all = [...names ?? []], some = (r: RegExp) => all.some((n) => r.test(n));
  return some(/^(?!(d3dx.*|desktop|config|settings|.*reshade.*)\.ini$).*\.ini$/) && !some(/\.(exe|bat|cmd|dll|msi|jar)$/) && (!some(/\.py$/) || (all.length <= 20 && some(/\.hlsl$/)));
}

/** Queue such a file. A tool's number is no mod's, so the mod keeps the page in its notes. */
export function queueToolFile(game: GameId, tool: GbMod, file: GbFile): Promise<QueueItem> {
  const r = buildRequest(game, tool, file);
  return queue.add({ ...r, gbModId: 0, alternates: [], main: null, meta: { ...r.meta, character: null, category: "Tools", source: null, others: false, notes: tool.url } });
}

/** What the author's links to other sites lead to, asked once in a while: the sites count how often they are. Null when a site doesn't
 *  give its files without a visit, or doesn't answer. */
export function sourceFiles(url: string): Promise<DirectFiles | null> {
  return cached(`direct:${url}`, 30 * 60_000, () => directFiles(url).then((d) => (d.files.length ? d : null), () => null));
}

/** Queue one of those files, as a file of the mod's GameBanana page. */
export async function queueDirectFile(game: GameId, mod: GbMod, f: DirectFiles["files"][number], replaces?: string): Promise<QueueItem | null> {
  const kept = await keptAlready(game, mod.id);
  if (kept) return kept;
  const r = buildRequest(game, mod, { id: 0, name: f.name, size: f.size ?? 0, description: "", added: f.added ?? 0, downloads: 0, md5: null, downloadUrl: f.url, analysis: null, archived: false }, replaces);
  const item = await queue.add({ ...r, swap: !!replaces, meta: { ...r.meta, source: { ...r.meta.source!, fileId: null } } });
  noteUsage("download queued", { game, kind: replaces ? "update" : "new" });
  doneHint("install");
  queuedFor(game);
  return item;
}

/** How many other files a download picked by gachamod may try after the first has no mod in it. */
const MAX_ALTERNATES = 3;

const SOURCE_WORDS = new Set(["blend", "blender", "blends", "blendfile", "blendfiles", "source", "sources", "src", "psd", "fbx", "obj"]);

/** A file for editing the mod rather than playing it: a Blender file, models or image sources. Mod pages often
 *  list one next to the mod, like "enhanced_xingqiu_blend.7z" described "Blend File". Read from the file's name and
 *  the start of its description; the archive itself is checked again once it is unpacked. */
export function isSourceFile(f: Pick<GbFile, "name" | "description">): boolean {
  const stem = f.name.toLowerCase().replace(/\.(zip|rar|7z|tar|gz)$/g, "");
  if (stem.split(/[^a-z0-9]+/).some((w) => SOURCE_WORDS.has(w))) return true;
  const d = f.description.trim().toLowerCase();
  return /^(the\s+)?(blend(er)?(\s+(files?|sources?))?|(source|project|model)\s+files?)\b/.test(d) || /\.blend\b/.test(d);
}

/** Files posted within this many seconds of each other are one release: its looks, or its parts. */
const BATCH = 86_400;
/** What a file's name and description say, without the letters GameBanana adds to a name that was taken. */
const says = (f: Pick<GbFile, "name" | "description">) => `${f.name.replace(/_[0-9a-f]{5}(?=\.\w+$)/i, "").replace(/\.\w+$/, "").replace(/[_\-.]+/g, " ")} ${f.description}`;
/** Beside a mod: pictures of it, examples, a readme. */
const BESIDE = /\b(screenshots?|previews?|examples?|showcase|readme)\b/i;
/** The mod loader, or its settings file, put beside a mod for players who have none. By the file's name only: a mod's
 *  description says "a 3dmigoto mod" too. */
const LOADER = /3d[ _-]?migoto|d3dx/i;
/** Goes over a mod or adds to it. */
const EXTRA = /\b(inis?|fix(ed)?|hot ?fix|patch|update file|add-?on|optional|replace|only|textures?|icons?|shader ?fix(es)?|tool|script|toggle)\b/i;
/** Its author says it goes over another file of the page, or needs one: "you MUST OVERWRITE the other versions with this one", "put this over
 *  the main file", "requires base mod", "MAIN MOD REQUIRED". */
const LEANS = new RegExp([
  /(?<!(n't|not|without|no need to) )\bover ?writ(e|es|ing)\b/,
  /\b(put|place|paste|install|extract|unzip|goes)\b[^.!?\n]{0,40}\b(over|on top of)\b[^.!?\n]{0,20}\b(mod|versions?|files?|main|original|base|others?|one)\b/,
  /\b(requires?|needs?|must have)\b[^.!?\n]{0,20}\b(main|base|original|og|other|full)\b ?(mods?|files?|version)?\b/,
  /\b(main|base|original|og|other) (mods?|files?)( is| are)? (required|needed)\b(?! for)/,
].map((r) => r.source).join("|"), "i");
/** Makes the mod work again after a game update. */
const REPAIR = /\b(fix(ed)?|hot ?fix|patch|update)\b|\b\d+[ .]\d+\b/i;

/** The file most players want. Of the files that came out with the newest one, the one downloaded most: they are looks of
 *  one version. A small patch or a few textures next to a mod twenty times its size isn't it. Checked against what is
 *  inside: right on 1,612 of 1,630 pages with several files (the newest file: 1,579). */
function mainFile(files: GbFile[]): GbFile | null {
  const batch = (l: GbFile[]) => {
    const newest = Math.max(...l.map((f) => f.added));
    return l.filter((f) => newest - f.added <= BATCH).sort((a, b) => b.downloads - a.downloads || b.added - a.added)[0] ?? null;
  };
  const kept = files.filter((f) => !BESIDE.test(says(f)) && !LOADER.test(f.name));
  const alone = kept.filter((f) => !LEANS.test(f.description));
  const list = alone.length ? alone : kept.length ? kept : files;
  const best = list.length ? batch(list) : null;
  if (!best || /\bmain\b/i.test(says(best)) || !(best.size < 300_000 || EXTRA.test(says(best)))) return best;
  const big = list.filter((f) => f.size >= best.size * 20 && f.downloads >= best.downloads);
  return big.length ? batch(big) : best;
}

/** A file that only says the mod is somewhere else ("please use alternate file sources", "dl link"). By its name, and it holds next to
 *  nothing: on the 1,000 pages with other sources that finds each of them and none of the 80 mods that small. */
const POINTS_ELSEWHERE = /\balt(ernat(e|ive))? (file )?(link|source)s?\b|\b(use|go to|see|check)( the)?( \w+)? (links?|sources?)\b|\b(dl|down ?load|mod) ?links?\b|\b(don'?t|do not) ?down ?load\b|\blinks? below\b|\bdown ?load( it)? (from|on|at) \w/i;
export const isStandIn = (mod: Pick<GbMod, "sources">, f: Pick<GbFile, "name" | "description" | "size">) => !!mod.sources?.length && f.size < 20_000 && POINTS_ELSEWHERE.test(says(f));

/** The files to install, best first: the one most players want (`mainFile`), the other mod files, then Blender and other
 *  source files, each newest first, and last what the virus scan flagged. Archived files are left out. */
export function installOrder(mod: Pick<GbMod, "files" | "sources">): GbFile[] {
  const current = mod.files.filter((f) => !f.archived && !isStandIn(mod, f)).sort((a, b) => b.added - a.added);
  const clean = current.filter((f) => !f.flagged), mods = clean.filter((f) => !isSourceFile(f)), main = mainFile(mods);
  return [...(main ? [main] : []), ...mods.filter((f) => f !== main), ...clean.filter((f) => isSourceFile(f)), ...current.filter((f) => f.flagged)];
}

/** How many files a page has to choose from: no old ones, no Blender files, no notes that lead elsewhere. */
export const filesToPick = (mod: GbMod): number => installOrder(mod).filter((f) => !isSourceFile(f)).length;
/** The same for a page that was read lately, null for any other. */
export function knownFilesToPick(modId: number): number | null {
  const mod = memo.get(`mod:${modId}`)?.value as GbMod | null | undefined;
  return mod ? filesToPick(mod) : null;
}
/** Out of how many files gachamod picked the ones it queued, by GameBanana mod, for the message once one is in. */
const pickedOf = new Map<number, number>();
/** Used up: only the install it was picked for says it. */
export function takePickedOf(modId: number): number | null {
  const n = pickedOf.get(modId) ?? null;
  pickedOf.delete(modId);
  return n;
}

/** The newest small file posted after a mod's main file that makes it work again after a game update ("patch_1-1_ini"). It
 *  goes over the main file. */
function patchesFor(mod: GbMod, main: GbFile): GbFile[] {
  const later = installOrder(mod).filter((f) => f !== main && !f.flagged && f.added > main.added && !isSourceFile(f) && !BESIDE.test(says(f)) && f.size < 300_000 && f.size * 20 <= main.size && REPAIR.test(says(f)));
  return later.sort((a, b) => b.added - a.added).slice(0, 1);
}

const PREREQUISITE = /\bprerequisite\b/i;

/** The files that only work together: numbered "1/2" and "2/2" or "part 1" and "part 2", each number once, with the one a
 *  page calls their prerequisite. Just the file itself when it stands alone. */
export function fileSet(mod: GbMod, file: GbFile): GbFile[] {
  const current = mod.files.filter((f) => !f.archived && !isSourceFile(f));
  const complete = (l: Array<{ n: number }>, of: number) => of > 1 && l.length === of && new Set(l.map((x) => x.n)).size === of && l.every((x) => x.n >= 1 && x.n <= of);
  const counted = current.flatMap((f) => { const m = /(?:^|\D)(\d{1,2})\s*\/\s*(\d{1,2})(?!\d)/.exec(f.description); return m ? [{ f, n: Number(m[1]), of: Number(m[2]) }] : []; });
  const mine = counted.find((x) => x.f === file);
  const same = mine ? counted.filter((x) => x.of === mine.of) : [];
  if (mine && complete(same, mine.of)) return [...current.filter((f) => PREREQUISITE.test(f.description)), ...same.map((x) => x.f)];
  const part = (f: GbFile) => /^(.*?)\bpart ?(\d{1,2})\b(.*)$/i.exec(says({ name: f.name, description: "" }).trim());
  const p = part(file);
  if (!p) return [file];
  const l = current.flatMap((f) => { const m = part(f); return m && m[1] === p[1] && m[3] === p[3] ? [{ f, n: Number(m[2]) }] : []; });
  return complete(l, l.length) ? l.map((x) => x.f) : [file];
}

// ── a mod for several looks of a character, each in a file of its own ──

const USUAL_WORD = /\b(base|default|original|og|normal|vanilla|usual|regular)\b/i;
/** "BEACH SKIN", "Swimsuit", "paid skin": the official outfit, on a page whose title says it has one. */
const SKIN_WORD = /\b(beach|summer|swimsuit|skin|outfit)\b/i;
const NO_SKIN = /\b(base|default|original|og|normal|vanilla|usual|regular|no|any|each|every|my|the|this|her|his) (skin|outfit|costume)\b/gi;
/** "Yuzuha (+Beach Skin)", "High Heels (OG+Skin)", "(Skin included)". */
const SKIN_TITLE = /[+&]\s*(?:[\w'\u2019/ ]{0,24}\s)?skins?\b|\bskins? included\b|\bboth skins\b/i;
/** Has every look in it already, or isn't one to take. */
const EVERY_LOOK = /\b(both|all|collection|pack)\b/i, NOT_A_LOOK = /\b(old|outdated|wip|textures?|dds)\b/i;

/** The look a file is for by its words: an official outfit's id, USUAL_LOOK, or null when they say more than one or none that is known. */
function lookOf(f: Pick<GbFile, "name" | "description">, outfits: Outfit[], promised: boolean): string | null {
  const text = words(says(f)).join(" "), named = outfits.filter((o) => [o.name, ...(o.aka ?? [])].some((p) => ` ${text} `.includes(` ${words(p).join(" ")} `)));
  if (named.length) return named.length === 1 && !USUAL_WORD.test(text) ? named[0]!.id : null;
  if (promised && SKIN_WORD.test(text.replace(NO_SKIN, " "))) return outfits.length === 1 ? outfits[0]!.id : null;
  return USUAL_LOOK;
}

/** The files of a page for the character's other looks, one for each, the one most like `file`: authors put the usual outfit and a
 *  bought one into files of their own, and each only shows on its own look. `mine`: the look `file` is for, when its hashes said so.
 *  Checked against what is inside, on 2,956 pages of characters with official outfits: all 15 it could be held against were right. */
export function otherLooks(game: GameId, mod: Pick<GbMod, "name" | "character" | "files">, file: Pick<GbFile, "id" | "name" | "description">, mine?: string): Array<{ look: string; file: GbFile }> {
  const outfits = outfitsOf(game, mod.character);
  if (!outfits.length || EVERY_LOOK.test(says(file))) return [];
  const promised = SKIN_TITLE.test(mod.name) || outfits.some((o) => ` ${words(mod.name.split("+").slice(1).join(" ")).join(" ")} `.includes(` ${words(o.name).join(" ")} `));
  const own = mine ?? lookOf(file, outfits, promised);
  if (!own) return [];
  const plain = (f: Pick<GbFile, "name" | "description">) => new Set(words(says(f)).filter((w) => !/^v?\d+[a-z]?$/.test(w) && !SKIN_WORD.test(w) && !USUAL_WORD.test(w)));
  const a = plain(file), like = (f: GbFile) => { const b = plain(f); return (2 * [...b].filter((w) => a.has(w)).length) / Math.max(1, a.size + b.size); };
  const best = new Map<string, GbFile>();
  for (const f of mod.files) {
    if (f.id === file.id || f.archived || f.flagged || isSourceFile(f) || f.size < INIS_MAX || BESIDE.test(says(f)) || EVERY_LOOK.test(says(f)) || NOT_A_LOOK.test(says(f))) continue;
    const look = lookOf(f, outfits, promised);
    // "nothing said" is the usual look only where the title says there is another
    if (!look || look === own || (look === USUAL_LOOK && !promised && !USUAL_WORD.test(says(f)))) continue;
    const was = best.get(look);
    if (!was || like(f) > like(was) || (like(f) === like(was) && f.downloads > was.downloads)) best.set(look, f);
  }
  return [...best].map(([look, f]) => ({ look, file: f }));
}

/** Queue the file for another look of a mod. It goes on beside the one for the look that is in. */
export function queueLook(game: GameId, mod: GbMod, look: string, file: GbFile): Promise<QueueItem> {
  const r = buildRequest(game, mod, file), outfit = findOutfit(game, mod.character, look);
  return queue.add({ ...r, main: null, meta: { ...r.meta, name: `${mod.name} (${outfit?.name ?? t("Usual outfit")})` } });
}

/** A file name without its version numbers and extension, to tell a new version of a file from an alternate one. */
export const fileStem = (name: string) => name.toLowerCase().replace(/\.(zip|rar|7z)$/, "").replace(/v?\d+([._-]\d+)*/g, "").replace(/[\s._-]+/g, "");

const MESH = /\.(ib|buf|vb)$/, MODELS = /\.(ib|buf|vb|dds)$/, ARCHIVE = /\.(zip|rar|7z)$/;
/** What a file adds to a mod, by its words: only one of the two files says it. */
const ALONG = [/\badd ?-?ons?\b|\boptional\b/i, /\b(weapons?|swords?|blades?|katanas?|claymores?|polearms?|spears?|scythes?|bows?|guns?|shields?|umbrellas?)\b/i, /\b(icons?|splash(es| ?arts?)?)\b/i];
/** Two files of a page go together (an outfit and its weapon, an add-on, an .ini that goes over it) instead of being versions of one thing.
 *  By the model and texture files GameBanana lists in them (`archiveFiles`): versions share them, parts don't. Checked against what the
 *  .inis of 4,188 real pairs change: of the versions 5 in 100 are called parts, and those are mostly an .ini for the other file. Two
 *  parts out of three are found. Without a list by their words. */
function goTogether(a: GbFile, inA: Set<string> | null, b: GbFile, inB: Set<string> | null): boolean {
  if (fileStem(a.name) === fileStem(b.name)) return false;
  const x = [...inA ?? []].filter((n) => MODELS.test(n)), y = [...inB ?? []].filter((n) => MODELS.test(n));
  if (x.length && y.length) return y.filter((n) => inA!.has(n)).length < .2 * Math.min(x.length, y.length);
  if (x.length && inB && [...inB].some((n) => n.endsWith(".ini")) && ![...inB].some((n) => ARCHIVE.test(n))) return true;
  return ALONG.some((w) => w.test(says(a)) !== w.test(says(b)));
}
/** The files in each of these downloads, as `archiveFiles` gives them. */
export async function listed(files: GbFile[], signal?: AbortSignal): Promise<Map<number, Set<string> | null>> {
  return new Map(await Promise.all(files.map(async (f) => [f.id, await cached(`files:${f.id}`, 30 * MIN5, () => archiveFiles(f.id, signal).catch(() => null))] as const)));
}
/** Which of the page's files that are in (`have`) each other one is a version of: null when it goes together with all of them. */
export async function versionsOf(mod: GbMod, have: number[], signal?: AbortSignal): Promise<Map<number, number | null>> {
  const mine = mod.files.filter((f) => have.includes(f.id)), others = mod.files.filter((f) => !have.includes(f.id) && !f.archived && !isSourceFile(f));
  if (!mine.length || !others.length) return new Map();
  const lists = await listed([...mine, ...others.slice(0, MAX_LISTED)], signal);
  return new Map(others.map((f) => [f.id, mine.find((m) => !goTogether(m, lists.get(m.id) ?? null, f, lists.get(f.id) ?? null))?.id ?? null]));
}
/** Pages with more files than this are rare, and each list is a question to GameBanana. */
const MAX_LISTED = 12;

/** The file of a page that updates an installed one, by the same rule as the update check. A mod whose file nobody knows (a page set by
 *  hand) gets the page's main one. `mods`: the library, whose other files of the page are no update. */
export function updateFile(mod: GbMod, had: Pick<ModEntry, "id" | "source"> & { sizeBytes?: number }, mods: ModEntry[] = []): GbFile | null {
  return updateOf({ ...had, installedAt: 0 }, notIn(mods, had as ModEntry, mod.files)) ?? (had.source?.fileId || had.source?.fileName ? null : bestFile(mod));
}

/** A tool's newest file that isn't archived. A tool's files are scripts, so its source files are what to take. */
export function newestFile(tool: GbMod): GbFile | null {
  return tool.files.filter((f) => !f.archived).sort((a, b) => b.added - a.added)[0] ?? null;
}

/** A fixer's script on its own, which only runs where Python is installed. */
const SCRIPT = /\b(source|src|python|py|script)\b/i;

/** The file of a fixer's page to run: the newest, or the program posted with it. Authors post the program and the script it's
 *  made from within minutes ("gifixversion72.exe", "gifixversion72.zip"), and most players have no Python for the script. */
export function fixerFile(tool: GbMod): GbFile | null {
  const newest = newestFile(tool);
  const release = tool.files.filter((f) => !f.archived && newest && newest.added - f.added < BATCH).sort((a, b) => b.added - a.added);
  return release.find((f) => /\.exe$/i.test(f.name)) ?? release.find((f) => !SCRIPT.test(says(f))) ?? newest;
}

/** The file to install by default (`mainFile`), passing over Blender and other source files while there is anything else. */
export function bestFile(mod: GbMod): GbFile | null {
  return installOrder(mod)[0] ?? null;
}

/** What the mod's page helps with: another file to pick there. */
export class SeePage extends Error {}
/** GameBanana has no file of the mod, only the author's links to it. */
export class OnlyElsewhere extends Error {}
/** Fetch a mod by id and queue its best file (used by Update badges in the library). `was`: the file of a removed copy that comes back. Rejects
 *  with an AbortError (`isAbort`) when the player closes the question which edition they want. */
export async function queueLatest(game: GameId, modId: number, replaces?: string, was?: string | null): Promise<QueueItem | null> {
  const mod = await modPage(modId);
  if (!mod) return null;
  // an update fetches the look that is installed
  const mods = replaces ? await library.list(game) : [], had = mods.find((m) => m.id === replaces && m.source?.modId === modId);
  const file = had ? updateFile(mod, had, mods) : bestFile(mod);
  // the badge was from a check that said otherwise
  if (!file && had?.updateAvailable) { await library.markUpdates(game, mods.filter((m) => m.updateAvailable && m !== had).map((m) => m.id)); emitApp({ type: "library-refresh", game }); }
  if (!file && mod.sources?.length) throw new OnlyElsewhere(t("{name} isn't on GameBanana itself. The mod's page has the links", { name: mod.name }));
  return file ? queueModFile(game, mod, file, replaces, true, was) : null;
}

// ── links ──

/** Mod and file ids from a GameBanana or gachamod link; null when it isn't one (a bare /dl/<fileId> link has no
 *  mod id, so it is null too). */
export function parseGbLink(url: string): { modId: number; fileId?: number } | null {
  let s = (url ?? "").trim();
  try { if (/%[0-9a-f]{2}/i.test(s)) s = decodeURIComponent(s); } catch { /* keep as is */ }
  const app = /^gachamod:\/\/mod\/(\d+)/i.exec(s);
  if (app) return { modId: Number(app[1]) };
  s = s.replace(/^gachamod:(\/\/)?/i, "");
  // a download page link can name one file: "/mods/download/637020#FileInfo_1821114"
  const info = /#FileInfo_(\d+)/i.exec(s);
  s = s.split("#")[0]!.split("?")[0]!;
  // the other 1-click shape, which Remote Install items use too: "gb/Mod/<modId>/https://gamebanana.com/mmdl/<fileId>"
  const gb = /^gb\/Mod\/(\d+)(?:\/(.*))?$/i.exec(s);
  if (gb) {
    const f = /gamebanana\.com\/(?:mm)?dl\/(\d+)/i.exec(gb[2] ?? "");
    return f ? { modId: Number(gb[1]), fileId: Number(f[1]) } : { modId: Number(gb[1]) };
  }
  const host = String.raw`^(?:https?:\/\/)?(?:www\.)?gamebanana\.com`;
  const mm = new RegExp(`${host}\\/mmdl\\/(\\d+),Mod,(\\d+)`, "i").exec(s);
  if (mm) return { modId: Number(mm[2]), fileId: Number(mm[1]) };
  const dl = new RegExp(`${host}\\/mods\\/download\\/(\\d+)`, "i").exec(s);
  if (dl) return info ? { modId: Number(dl[1]), fileId: Number(info[1]) } : { modId: Number(dl[1]) };
  const page = new RegExp(`${host}\\/mods\\/(\\d+)(?:[\\/,]|$)`, "i").exec(s);
  if (page) return { modId: Number(page[1]) };
  return null;
}

/** A file id from a bare /dl/<fileId> link (it has no mod id). */
export function fileIdFromLink(url: string): number | null {
  const m = /gamebanana\.com\/dl\/(\d+)/i.exec(url ?? "");
  return m ? Number(m[1]) : null;
}

// ── description HTML ──

const KEEP = new Set(["p", "br", "b", "strong", "i", "em", "u", "s", "a", "img", "ul", "ol", "li", "h1", "h2", "h3", "h4", "blockquote", "span", "div", "hr", "table", "thead", "tbody", "tfoot", "tr", "td", "th", "caption", "pre", "code", "sup", "sub", "small", "mark"]);
const DROP = new Set(["script", "style", "noscript", "template", "object", "embed", "svg", "math", "form", "input", "button", "select", "textarea", "link", "meta", "head", "title", "audio", "video", "canvas"]);
/** Tags written another way. */
const RENAME: Record<string, string> = { del: "s", strike: "s", ins: "u", h5: "h4", h6: "h4", center: "div", font: "span", big: "strong", tt: "code", kbd: "code", figure: "div", figcaption: "small", section: "div", article: "div" };
/** GameBanana's colour classes ("RedColor") as CSS colours; the page keeps them readable in light and dark. */
const GB_COLORS: Record<string, string> = { red: "#e5484d", green: "#30a46c", blue: "#3e8ed0", purple: "#8e4ec6", orange: "#f76b15", yellow: "#e2b203", pink: "#d6409f", grey: "#8b8d98", gray: "#8b8d98", brown: "#a18072", cyan: "#05a2c2", teal: "#12a594", white: "#ededed", black: "#1c1c1c" };

function safeUrl(raw: string | null): string | null {
  if (!raw) return null;
  try {
    const u = new URL(raw.trim(), "https://gamebanana.com/");
    return u.protocol === "https:" ? u.href : null;
  } catch { return null; }
}

/** Whether link text shows a web address on another site than `href` ("https://gamebanana.com/mods/1" on a link to
 *  gamebanana-mods.example). Text with no address in it ("Download here") never counts. */
export function namesOtherHost(text: string, href: string): boolean {
  let host: string;
  try { host = new URL(href).hostname.replace(/^www\./, ""); } catch { return false; }
  const shown = text.trim();
  const re = /(?:https?:\/\/|\bwww\.)([\p{L}\p{N}-]+(?:\.[\p{L}\p{N}-]+)*\.[\p{L}]{2,})|^([\p{L}\p{N}-]+(?:\.[\p{L}\p{N}-]+)*\.[\p{L}]{2,})(?=[/:?#]|$)/giu;
  for (let m = re.exec(shown); m; m = re.exec(shown)) {
    let tok: string;
    try { tok = new URL(`https://${m[1] ?? m[2]}`).hostname.replace(/^www\./, ""); } catch { return true; }
    if (tok !== host && !host.endsWith(`.${tok}`)) return true;
  }
  return false;
}

/** A colour from markup, only in shapes that can't carry anything else (#hex, rgb() numbers, a colour word). */
function safeColor(raw: string | null | undefined): string | null {
  const v = (raw ?? "").trim().toLowerCase();
  if (/^#[0-9a-f]{3,8}$/.test(v)) return v;
  if (/^[0-9a-f]{6}$/.test(v)) return `#${v}`;
  if (/^rgba?\(\s*[\d.]+%?\s*,?\s*[\d.]+%?\s*,?\s*[\d.]+%?\s*([,/]\s*[\d.]+%?\s*)?\)$/.test(v)) return v;
  if (/^[a-z]{3,20}$/.test(v) && !["inherit", "initial", "unset", "revert", "currentcolor", "transparent"].includes(v)) return GB_COLORS[v] ?? v;
  return null;
}

function youtubeId(src: string | null): string | null {
  const m = src ? /(?:youtube(?:-nocookie)?\.com\/(?:embed\/|shorts\/|watch\?(?:.*&)?v=)|youtu\.be\/)([\w-]{6,})/i.exec(src) : null;
  return m ? m[1]! : null;
}

/** Where a GameBanana link points inside the app: a member's page, a mod's page or a tool's page. A mod's download
 *  page ("https://gamebanana.com/mods/download/637020#FileInfo_1821114") opens the mod's page too. */
export function gbLinkTarget(url: string): { member: number } | { mod: number } | { tool: number } | null {
  const m = /^https:\/\/(?:www\.)?gamebanana\.com\/(members|mods|tools)\/(?:download\/)?(\d+)(?:[/?#]|$)/i.exec(url);
  if (!m) return null;
  const kind = m[1]!.toLowerCase(), id = Number(m[2]);
  return kind === "members" ? { member: id } : kind === "tools" ? { tool: id } : { mod: id };
}

/** The tool id of a GameBanana tool link ("https://gamebanana.com/tools/24821"), else null. */
export function gbToolId(url: string | null | undefined): number | null {
  const t = gbLinkTarget((url ?? "").trim());
  return t && "tool" in t ? t.tool : null;
}

/** The safe part of an element's style attribute and its old width, size, face and align attributes
 *  (lib/inlineStyle.ts). */
function styleOf(el: Element, raw: string, tag: string) {
  return inlineStyle(`${attrStyle(raw, (k) => el.getAttribute(k))}; ${el.getAttribute("style") ?? ""}`, tag);
}

/** rgb() greys in a style attribute are text pasted from GameBanana's own page (rgb(226, 226, 226)), not a colour
 *  the author picked. */
function pastedGrey(v: string | undefined): boolean {
  const m = /^\s*rgba?\(\s*(\d{1,3})\s*,?\s*(\d{1,3})\s*,?\s*(\d{1,3})/i.exec(v ?? "");
  if (!m) return false;
  const [r, g, b] = [Number(m[1]), Number(m[2]), Number(m[3])];
  return Math.max(r, g, b) - Math.min(r, g, b) < 8;
}

/** Description HTML with everything unsafe removed and GameBanana's own markup made portable (docs/spec.md):
 *  - links keep their text and carry the address in data-href (no href); the page opens them (GameBanana mod and
 *    member links inside the app, others in the browser)
 *  - colours (font color, style color, "RedColor" classes) become class "gb-fc" with --gbc, which the page clamps to a
 *    lightness that reads in the current scheme
 *  - spoilers become class "gb-spoiler" (hidden until clicked), centred blocks class "gb-center"
 *  - YouTube embeds become a link card with the video's thumbnail; other iframes are dropped
 *  - images keep only an https src (class "gb-dimg"; the page opens them in the lightbox) and the width the author
 *    gave them
 *  - inline styles and old width/size/face/align attributes keep what lib/inlineStyle.ts allows (gb-* classes and
 *    --gb* variables, drawn by screens/browse/gb-inline.css) */
export function sanitizeHtml(html: string): string {
  if (!html) return "";
  const doc = new DOMParser().parseFromString(html, "text/html");
  const out = doc.createElement("div");
  const copy = (from: Node, to: Node) => {
    for (const n of Array.from(from.childNodes)) {
      if (n.nodeType === Node.TEXT_NODE) { to.appendChild(doc.createTextNode(n.textContent ?? "")); continue; }
      if (n.nodeType !== Node.ELEMENT_NODE) continue;
      const el = n as Element;
      const raw = el.tagName.toLowerCase();
      if (DROP.has(raw)) continue;
      if (raw === "iframe") {
        const id = youtubeId(el.getAttribute("src"));
        if (!id) continue;
        const a = doc.createElement("span");
        a.setAttribute("data-href", `https://www.youtube.com/watch?v=${id}`);
        a.setAttribute("class", "gb-yt");
        a.setAttribute("title", t("Watch on YouTube"));
        a.setAttribute("role", "link");
        a.setAttribute("tabindex", "0");
        const img = doc.createElement("img");
        img.setAttribute("src", `https://img.youtube.com/vi/${id}/hqdefault.jpg`);
        img.setAttribute("alt", "");
        img.setAttribute("loading", "lazy");
        img.setAttribute("decoding", "async");
        const label = doc.createElement("span");
        label.setAttribute("class", "gb-yt-t");
        label.textContent = t("Watch on YouTube");
        a.append(img, label);
        to.appendChild(a);
        continue;
      }
      const tag = RENAME[raw] ?? raw;
      if (!KEEP.has(tag)) { copy(el, to); continue; }
      if (tag === "img") {
        const src = safeUrl(el.getAttribute("src") ?? el.getAttribute("data-src"));
        if (!src) continue;
        const img = doc.createElement("img");
        img.setAttribute("src", src);
        img.setAttribute("alt", el.getAttribute("alt") ?? "");
        const st = styleOf(el, raw, "img");
        img.setAttribute("class", ["gb-dimg", ...st.classes].join(" "));
        if (st.style) img.setAttribute("style", st.style);
        img.setAttribute("loading", "lazy");
        img.setAttribute("decoding", "async");
        to.appendChild(img);
        continue;
      }
      const clean = doc.createElement(tag);
      const classes: string[] = [];
      const cls = ` ${el.getAttribute("class") ?? ""} `;
      if (raw === "center" || (el.getAttribute("align") ?? "").toLowerCase() === "center") classes.push("gb-center");
      if (/\sSpoiler\s/.test(cls)) { classes.push("gb-spoiler"); clean.setAttribute("tabindex", "0"); clean.setAttribute("role", "button"); clean.setAttribute("title", t("Spoiler: click to show")); }
      // a colour: <font color>, style="color: ...", or GameBanana's colour classes
      const styleColor = /(?:^|;)\s*color\s*:\s*([^;]+)/i.exec(el.getAttribute("style") ?? "")?.[1];
      const classColor = /\s([A-Z][a-z]+)Color\s/.exec(cls)?.[1];
      const color = safeColor(raw === "font" ? el.getAttribute("color") : null) ?? (pastedGrey(styleColor) ? null : safeColor(styleColor)) ?? (classColor ? GB_COLORS[classColor.toLowerCase()] ?? null : null);
      const st = styleOf(el, raw, tag);
      classes.push(...st.classes);
      if (color) classes.push("gb-fc");
      const style = [color ? `--gbc: ${color}` : "", st.style].filter(Boolean).join("; ");
      if (style) clean.setAttribute("style", style);
      let href: string | null = null;
      if (tag === "a") {
        href = safeUrl(el.getAttribute("href"));
        if (href) {
          clean.setAttribute("data-href", href);
          clean.setAttribute("title", href);
          classes.push("gb-link");
          clean.setAttribute("role", "link");
          clean.setAttribute("tabindex", "0");
        }
      }
      if (tag === "td" || tag === "th") {
        for (const k of ["colspan", "rowspan"]) { const v = el.getAttribute(k); if (v && /^\d{1,2}$/.test(v)) clean.setAttribute(k, v); }
      }
      if (tag === "ol") { const v = el.getAttribute("start"); if (v && /^\d{1,4}$/.test(v)) clean.setAttribute("start", v); }
      if (classes.length) clean.setAttribute("class", [...new Set(classes)].join(" "));
      copy(el, clean);
      // link text that names a different site than the link opens shows the real address instead
      if (href && namesOtherHost(clean.textContent ?? "", href)) clean.textContent = href;
      to.appendChild(clean);
    }
  };
  copy(doc.body, out);
  return out.innerHTML;
}

/** The best image URL for a width in CSS pixels. */
export function imageAt(img: GbImage | null | undefined, width: number): string | undefined {
  if (!img) return undefined;
  if (width <= 100 && img.s100) return img.s100;
  if (width <= 220 && img.s220) return img.s220;
  if (width <= 530 && img.s530) return img.s530;
  if (width <= 800 && img.s800) return img.s800;
  return img.full;
}

/** The smallest copy that fills a box `w` by `h` device pixels with object-fit: cover without looking soft. A picture
 *  wider than the box is drawn at the box's height, so it needs more width than the box has. Never the full picture
 *  when a copy exists: without an 800 copy that is often 2000 px wide and several hundred KB. */
export function imageToCover(img: GbImage | null | undefined, w: number, h: number): string | undefined {
  if (!img) return undefined;
  const ratio = img.width && img.height ? img.width / img.height : 16 / 9;
  // stretching by up to 15% doesn't show
  const need = Math.max(w, h * ratio) / 1.15;
  const copies: [number, string | undefined][] = [[100, img.s100], [220, img.s220], [530, img.s530], [800, img.s800]];
  for (const [size, url] of copies) if (url && size >= need) return url;
  return img.s800 ?? img.s530 ?? img.s220 ?? img.full;
}
