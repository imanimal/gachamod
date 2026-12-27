// Finds the GameBanana page of a mod that came without one: by its preview, when that is a picture of a page
// (lib/pictureMatch.ts). Two ways in:
//   what Browse shows anyway   each picture on a card or a mod's page is compared with those mods' previews while the page is idle.
//                              No picture is asked for: they come out of the browser's own store
//   "Find on GameBanana"       asks for the character's list too, a few pages of it, and says what it found over the results
//                              (IsThis.tsx)
// A mod is linked by itself only when the picture is the same one and the name or the character fits, and one page alone does
// that. Anything less waits for "Find on GameBanana" and asks. All that is found in one go is one step to undo. A page the
// player took away isn't found again by itself (`noPage`). Owner: BROWSE area.
import { useSyncExternalStore } from "react";
import { fileUrl, library, type GameId, type ModEntry, type ModSource } from "../../lib/api";
import { background } from "../../lib/clickWait";
import { characterList, isAbort, listMods, lookForUpdates, type GbCard, type GbImage } from "../../lib/gamebanana";
import { record } from "../../lib/history";
import { t, tn } from "../../lib/i18n";
import { compare, namesTell, printOf, READ, type Match, type Print } from "../../lib/pictureMatch";
import { allGames, currentGame, emitApp, go } from "../../lib/store";
import { publish } from "../library/data";
import { modUpdateCheckPref } from "../settings/automatic";
import { libIndexNow } from "./state";

// ── prints ──

let paper: OffscreenCanvasRenderingContext2D | null = null;
async function printFrom(src: Blob | HTMLImageElement, ratio?: number): Promise<Print | null> {
  const whole = ratio === undefined ? await createImageBitmap(src) : null;
  const by = ratio ?? whole!.width / whole!.height;
  const b = await createImageBitmap(whole ?? src, { resizeWidth: READ, resizeHeight: READ, resizeQuality: "medium" });
  whole?.close();
  paper ??= new OffscreenCanvas(READ, READ).getContext("2d", { willReadFrequently: true });
  // see-through parts count as gray, so what lies unseen under them doesn't
  paper!.fillStyle = "#808080";
  paper!.fillRect(0, 0, READ, READ);
  paper!.drawImage(b, 0, 0);
  b.close();
  return printOf(paper!.getImageData(0, 0, READ, READ).data, by);
}

/** A picture on GameBanana. With its `ratio` known it is decoded and shrunk away from the page's own thread, which spends half a
 *  millisecond on it. */
async function webPrint(url: string, ratio?: number, signal?: AbortSignal): Promise<Print | null> {
  const r = await fetch(url, { cache: "force-cache", signal });
  return r.ok ? printFrom(await r.blob(), ratio) : null;
}
const ratioOf = (i: GbImage) => (i.width && i.height ? i.width / i.height : undefined);

/** A mod's own preview. The files of this PC can only be read as pictures here. */
async function ownPrint(m: ModEntry): Promise<Print | null> {
  const url = fileUrl(m.thumb ?? m.preview);
  if (!url) return null;
  const img = new Image();
  img.crossOrigin = "anonymous";
  img.src = url;
  await img.decode();
  return printFrom(img, img.naturalWidth / img.naturalHeight);
}

/** The previews of mods without a page, by their address: a new picture gets a new print. */
const own = new Map<string, Promise<Print | null>>();
const ownOf = (m: ModEntry) => {
  const key = m.thumb ?? m.preview!;
  let p = own.get(key);
  if (!p) own.set(key, p = ownPrint(m).catch(() => null));
  return p;
};

// ── what was seen ──

interface Seen { game: GameId; card: GbCard; url: string; ratio: number; print?: Print | null }
const seen = new Map<string, Seen>();
let todo: Seen[] = [];
/** How a page's picture fits a mod: `hits.get(mod id)!.get(page id)`. */
interface Hit { card: GbCard; is: Match; off: number }
const hits = new Map<string, Map<number, Hit>>();
const refused = new Set<string>();
const pair = (modId: string, page: number) => `${modId}|${page}`;

function note(m: ModEntry, mine: Print | null, card: GbCard, print: Print | null | undefined): Hit | null {
  const c = mine && print ? compare(mine, print) : null;
  if (!c) return null;
  let of = hits.get(m.id);
  if (!of) hits.set(m.id, of = new Map());
  const had = of.get(card.id), hit = had && had.off <= c.off ? had : { card, ...c };
  of.set(card.id, hit);
  return hit;
}

const VERY = 0.005;
/** The one page whose picture is the mod's and whose name or character fits. */
export function sureOf(m: Pick<ModEntry, "id" | "name" | "folder" | "character">, found: Iterable<Hit>): GbCard | null {
  const hit = [...found].filter((h) => h.is === "same" && !refused.has(pair(m.id, h.card.id))), same = hit.map((h) => h.card);
  const who = m.character?.trim().toLowerCase();
  const named = same.filter((c) => [m.name, m.folder].some((n) => namesTell(n, c.name, m.character ?? c.character)));
  // without the name it has to be the very picture: a recolor's often differs in the middle only
  const fits = named.length ? named : hit.filter((h) => h.off <= VERY && !!who && h.card.character?.toLowerCase() === who).map((h) => h.card);
  // the same picture on another page of the same creator is an older or another edition: only the name can tell them apart
  return fits.length === 1 && (named.length === 1 || same.length === 1) ? fits[0]! : null;
}

/** A picture of a page has loaded in `img`. */
export function sawPicture(game: GameId, card: GbCard, img: HTMLImageElement) {
  const url = img.currentSrc;
  if (!/^https:\/\/images\.gamebanana\.com\//.test(url)) return;
  if (!seen.has(url)) {
    const s: Seen = { game, card, url, ratio: img.naturalWidth / img.naturalHeight };
    seen.set(url, s);
    todo.push(s);
    if (seen.size > 3000) { const old = seen.values().next().value!; seen.delete(old.url); todo = todo.filter((x) => x !== old); }
  }
  here = game;
  soon();
}

/** The game whose pictures came last. */
let here: GameId | null = null, working = false, tries = 0;
/** A theme that always moves something leaves no long pause between its frames: after half a second it goes on in a short one. */
const idle = (f: () => void) => window.requestIdleCallback(f, { timeout: 500 });
function soon() {
  if (working) return;
  working = true;
  idle(() => void background(step));
}

const compared = new Map<string, Print | null>();
/** One picture at a time, each in a moment the page has nothing to do: first the previews of mods it doesn't know yet, then what
 *  was seen. Without mods like that the pictures wait until there is one. */
async function step() {
  const game = here!, loose = libIndexNow(game).loose.filter((m) => !m.noPage);
  const fresh = loose.find((m) => !compared.has(keyOf(m))), next = loose.length ? todo.findIndex((s) => s.game === game) : -1;
  try {
    if (fresh) {
      const mine = await ownOf(fresh);
      compared.set(keyOf(fresh), mine);
      for (const s of seen.values()) if (s.game === game && s.print) note(fresh, mine, s.card, s.print);
    } else if (next >= 0) {
      const s = todo.splice(next, 1)[0]!;
      s.print = await webPrint(s.url, s.ratio).catch(() => null);
      if (s.print) for (const m of loose) note(m, compared.get(keyOf(m)) ?? null, s.card, s.print);
    }
  } finally { working = false; }
  if (fresh || next >= 0) { tries = 0; soon(); }
  // the list of mods may still be on its way
  else if (!loose.length && tries < 5) { tries++; window.setTimeout(soon, 1500); }
  else settleSoon();
}
const keyOf = (m: ModEntry) => `${m.id}|${m.thumb ?? m.preview}`;

let settling = 0;
/** What was found is linked once the pictures stop coming, so a scroll through Browse is one step and one message. */
function settleSoon() {
  window.clearTimeout(settling);
  if (hits.size) settling = window.setTimeout(() => void background(settle), 2500);
}
async function settle() {
  for (const game of new Set([...seen.values()].map((x) => x.game))) {
    const sure = libIndexNow(game).loose.flatMap((m) => {
      const card = m.noPage ? null : sureOf(m, hits.get(m.id)?.values() ?? []);
      return card ? [{ m, card }] : [];
    });
    if (sure.length) await linkByItself(game, sure).catch((e) => console.warn("Linking mods to their pages:", e));
  }
}

// ── linking ──

const sourceOf = (c: GbCard): ModSource => ({ site: "gamebanana", modId: c.id, fileId: null, url: c.url, submitter: c.submitter?.name ?? null, fileName: null, remoteUpdated: null });

async function setPages(game: GameId, links: Array<{ id: string; source: ModSource | null }>, itself = false): Promise<ModEntry[]> {
  const changed = await library.setPages(game, links, itself);
  for (const l of links) if (l.source) hits.delete(l.id);
  if (changed.length) publish(game, { changed, removed: [], notes: [] });
  return changed;
}

/** Undo takes the pages away again, which keeps them from being found once more. */
const steps = (game: GameId, links: Array<{ id: string; source: ModSource }>) => ({
  undo: () => setPages(game, links.map((l) => ({ id: l.id, source: null }))),
  redo: () => setPages(game, links),
});

async function linkByItself(game: GameId, sure: Array<{ m: ModEntry; card: GbCard }>): Promise<ModEntry[]> {
  const links = sure.map(({ m, card }) => ({ id: m.id, source: sourceOf(card) }));
  const changed = await setPages(game, links, true);
  const n = changed.length;
  if (!n) return changed;
  const made = new Set(changed.map((m) => m.id));
  record({ label: tn(n, "Found the GameBanana page of {n} mod", "Found the GameBanana page of {n} mods"), ...steps(game, links.filter((l) => made.has(l.id))) });
  void updatesOf(game, changed);
  return changed;
}

/** Whether the mods that just got a page have an update there, as the check at the start of a visit would say. */
async function updatesOf(game: GameId, mods: ModEntry[]) {
  await modUpdateCheckPref.ready;
  if (!modUpdateCheckPref.get()) return;
  const { ids } = await lookForUpdates(mods);
  if (!ids.length) return;
  const due = new Set(ids);
  await library.markUpdates(game, (await library.list(game)).filter((m) => m.updateAvailable || due.has(m.id)).map((m) => m.id));
  emitApp({ type: "library-refresh", game });
}

/** The player says which page is the mod's. */
export async function linkPage(game: GameId, m: Pick<ModEntry, "id" | "name">, card: GbCard) {
  const links = [{ id: m.id, source: sourceOf(card) }];
  const changed = await setPages(game, links);
  if (!changed.length) return;
  record({ label: t("Linked {name} to the GameBanana page", { name: m.name }), brief: t("Linked the mod to the GameBanana page"), ...steps(game, links) });
  if (look?.modId === m.id) say({ ...look, state: "linked", hits: [card] });
  void updatesOf(game, changed);
}

/** Takes a mod's page away, for one that is another mod's. */
export async function unlinkPage(game: GameId, m: ModEntry) {
  if (!m.source) return;
  const links = [{ id: m.id, source: m.source }], s = steps(game, links);
  await s.undo();
  record({ label: t("Removed the GameBanana link of {name}", { name: m.name }), brief: t("Removed the mod's GameBanana link"), undo: s.redo, redo: s.undo });
}

// ── "Find on GameBanana" ──

export interface Look {
  game: GameId; modId: string; name: string; character: string | null;
  /** The words Browse searches for: the strip goes with them. */
  asked: string;
  state: "looking" | "asks" | "linked" | "none"; done: number; of: number; hits: GbCard[];
}
let look: Look | null = null, stop: AbortController | null = null;
const subs = new Set<() => void>();
function say(l: Look | null) { look = l; subs.forEach((f) => f()); }
export const useLook = (game: GameId): Look | null => {
  const l = useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => look);
  return l?.game === game ? l : null;
};
export function dropLook() { stop?.abort(); say(null); }

/** Not this page: it isn't offered for the mod again until gachamod starts the next time. */
export function refuse(card: GbCard) {
  if (!look) return;
  refused.add(pair(look.modId, card.id));
  const left = look.hits.filter((h) => h.id !== card.id);
  say(left.length ? { ...look, hits: left } : null);
}

/** Look for a mod on GameBanana (it has no page): Browse searches for its name, and its preview is compared with the pictures of
 *  its character's mods there. */
export function findOnline(m: { modId: string; name: string }) {
  go({ view: "browse", search: m.name });
  const game = currentGame();
  if (game) void lookByPicture(game.id, m).catch((e) => { if (!isAbort(e)) { console.warn("Looking for a mod by its picture:", e); say(null); } });
}

const PAGES = 3, PER = 50;
async function lookByPicture(game: GameId, asked: { modId: string; name: string }) {
  dropLook();
  const c = stop = new AbortController(), gbGameId = allGames().find((g) => g.id === game)?.gamebananaId;
  const m = (await library.list(game)).find((x) => x.id === asked.modId);
  if (!gbGameId || !m?.preview || m.source || c.signal.aborted) return;
  const l: Look = { game, modId: m.id, name: m.name, character: m.character, asked: asked.name, state: "looking", done: 0, of: 0, hits: [] };
  say(l);
  const mine = await ownOf(m);
  if (c.signal.aborted) return;
  // nothing on it to go by
  if (!mine) { say(null); return; }
  const who = m.character?.toLowerCase();
  const category = who ? (await characterList(game).catch(() => [])).find((x) => x.name.toLowerCase() === who)?.id ?? null : null;
  const found = new Map<number, Hit>(), done = new Set<number>();
  const add = (h: Hit | null) => { if (h) found.set(h.card.id, h); };
  for (const h of hits.get(m.id)?.values() ?? []) add(h);
  for (const s of seen.values()) if (s.game === game && s.print) { add(note(m, mine, s.card, s.print)); }
  let all = 0;
  for (let page = 1; page <= (category ? PAGES : 1) && !sureOf(m, found.values()); page++) {
    const r = await listMods(category ? { gbGameId, categoryId: category, sort: "popular", page, perPage: PER, signal: c.signal } : { gbGameId, search: m.name, sort: "relevance", page, signal: c.signal });
    if (c.signal.aborted) return;
    const cards = r.items.filter((x) => x.image && !done.has(x.id));
    all += cards.length;
    const next = cards.values();
    // eight at a time, and the count moves with them
    await Promise.all(Array.from({ length: 8 }, async () => {
      for (const card of next) {
        done.add(card.id);
        const url = card.image!.s220 ?? card.image!.s100 ?? card.image!.s530;
        if (url) add(note(m, mine, card, await webPrint(url, ratioOf(card.image!), c.signal).catch(() => null)));
        if (c.signal.aborted) return;
        say({ ...l, done: done.size, of: all });
      }
    }));
    if (c.signal.aborted) return;
    if (r.complete) break;
  }
  const sure = m.noPage ? null : sureOf(m, found.values());
  if (sure && (await linkByItself(game, [{ m, card: sure }])).length) { say({ ...l, state: "linked", hits: [sure] }); return; }
  const maybe = [...found.values()].filter((h) => !refused.has(pair(m.id, h.card.id))).sort((a, b) => a.off - b.off).slice(0, 3).map((h) => h.card);
  say({ ...l, state: maybe.length ? "asks" : "none", of: all, hits: maybe });
}
