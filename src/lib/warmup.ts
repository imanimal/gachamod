// The first time a game is opened in a session: refresh its character list from GameBanana (at most once a day) and
// scan its Mods folder, so every screen (Home included) shows real mods and mods get their characters from their
// folders before anything else asks. Runs quietly in the background. Settings, Online lookups can turn the character
// list refresh off (onlineCharactersPref).
//
// Also once a session per game, from the start on: the pictures each screen had in view the last time it opened
// (localStorage gm.warm.<game>, noted by rememberScreen) are fetched and decoded, the screen on now first, then the rest
// newest first, so each screen's first visit draws with its pictures (LazyImg's cache) instead of filling in.
// The roster's portraits are looked up, the mod viewer's code is loaded and Browse's first page is read the same way. Owner: skeleton.
import { characters, type GameId, type GameState } from "./api";
import { characterList } from "./gamebanana";
import { onlinePicturesPref } from "./prefs";
import { requestPortraits } from "./portraits";
import { scanFresh, scanMods, scanningMods } from "./scan";
import { currentGame, emitApp, type Route } from "./store";
import { preloadPicture } from "../ui/LazyImg";
import { splashOver } from "../splash/splash";

const done = new Set<string>();
const DAY = 86_400_000;

function lastSync(game: string): number {
  try { return Number(localStorage.getItem(`gm.charsync.${game}`)) || 0; } catch { return 0; }
}
function markSync(game: string) {
  try { localStorage.setItem(`gm.charsync.${game}`, String(Date.now())); } catch { /* storage off */ }
}

export async function warmUp(game: GameState): Promise<void> {
  if (!game.modsDir || done.has(game.id)) return;
  done.add(game.id);
  // not during the opening: it needs every frame
  await splashOver;
  // the roster changed: a read of the folder that started before it matched mods against the old one
  let synced = false;
  try {
    if (game.gbCharacterCategory && Date.now() - lastSync(game.id) > DAY) {
      const have = await characters.list(game.id).catch(() => []);
      const refs = await characterList(game.id);
      if (refs.length) {
        await characters.sync(game.id, refs.map((r) => ({ name: r.name, gbCategoryId: r.id, icon: r.icon })));
        markSync(game.id);
        synced = true;
      } else if (have.some((c) => c.icon)) markSync(game.id);
    }
  } catch (e) {
    console.warn("character list:", e);
  }
  try {
    // Home and Mods read the folder when they open: join that read, or skip one that just finished, so a launch reads
    // the folder once
    if (synced) {
      if (scanningMods(game.id)) await scanMods(game.id).catch(() => {});
      await scanMods(game.id, "warmup");
    } else if (scanningMods(game.id) || !scanFresh(game.id)) await scanMods(game.id, "warmup");
    // the screen that started a read refreshes only its own list: the counts and Browse read the library again
    emitApp({ type: "library-refresh", game: game.id });
  } catch (e) {
    console.warn("first scan:", e);
    done.delete(game.id);
  }
}

// ── each screen's pictures, ready before it opens ──

/** A picture as a LazyImg asked for it (`src`) and the address it showed (`url`: another size, for some). */
type Pic = [src: string, url: string];
interface SeenScreen { at: number; pics: Pic[] }
const SCREENS_KEPT = 16;
const PICS_PER_SCREEN = 48;
const PICS_WARMED = 240;
const warmed = new Set<GameId>();

const seenKey = (game: GameId) => `gm.warm.${game}`;
function readSeen(game: GameId): Record<string, SeenScreen> {
  try { return JSON.parse(localStorage.getItem(seenKey(game)) ?? "{}") as Record<string, SeenScreen>; } catch { return {}; }
}

/** A screen as its pictures are remembered: the view, and the tab, character, type of mod, profile or creator on it. */
export function screenKey(r: Route): string {
  return [r.view, r.tab ?? "", r.character ?? "", r.kind ?? "", r.profile ?? "", r.user ?? ""].join("|");
}

/** At a game's first open this session: fetch and decode what its screens showed last, the one on now `at` first, and
 *  look up the roster's portraits. Nothing waits for it. */
export function warmScreens(game: GameId, at: Route): void {
  if (warmed.has(game)) return;
  warmed.add(game);
  void splashOver.then(() => fetchScreens(game, at));
}
function fetchScreens(game: GameId, at: Route): void {
  const seen = readSeen(game), key = screenKey(at);
  const urls = new Set<string>();
  const fresh = (s: SeenScreen | undefined) => (s?.pics ?? []).filter(([, url]) => !urls.has(url) && !!urls.add(url));
  const here = fresh(seen[key]);
  const rest = Object.entries(seen).filter(([k]) => k !== key).sort((a, b) => b[1].at - a[1].at)
    .flatMap(([, s]) => fresh(s)).slice(0, Math.max(0, PICS_WARMED - here.length));
  const first = Promise.all(here.map(([src, url]) => preloadPicture(src, url)));
  // the other screens' pictures a few at a time, so they never crowd out what the screen on now is still loading
  const next = async () => { for (let p = rest.shift(); p; p = rest.shift()) await preloadPicture(p[0], p[1]); };
  void first.then(() => Promise.all(Array.from({ length: 6 }, next)));
  void onlinePicturesPref.ready.then(() => characters.list(game)).then((list) => requestPortraits(game, list.map((c) => c.name))).catch(() => {});
  // the mod viewer (Mods, a mod's details) is the one screen part that loads its code when first opened
  void first.then(() => import("../screens/library/ModViewer")).catch(() => {});
  // the profile list, so Profiles opens with it instead of a blank frame
  void first.then(() => import("../screens/profiles/data")).then((m) => m.loadProfiles(game)).catch(() => {});
  readFront(game);
  window.removeEventListener("focus", backAgain);
  window.addEventListener("focus", backAgain);
}
/** Browse's first page, so the newest is there before it opens. */
const readFront = (game: GameId) => { void import("../screens/browse/frontPage").then((m) => m.warmFront(game)).catch((e) => console.warn("Browse's first page:", e)); };
const backAgain = () => { const g = currentGame(); if (g && warmed.has(g.id)) readFront(g.id); };

const inView = (el: Element) => {
  const b = el.getBoundingClientRect();
  return b.width > 0 && b.height > 0 && b.bottom > 0 && b.right > 0 && b.top < innerHeight && b.left < innerWidth;
};
/** The pictures in view on the screen, or null while it still shows a Waiting line or a picture that hasn't arrived. */
function drawnPictures(): HTMLImageElement[] | null {
  const view = document.querySelector(".app > .view");
  if (!view || [...view.querySelectorAll(".waiting")].some(inView)) return null;
  const pics = [...view.querySelectorAll("img")].filter(inView);
  return pics.some((i) => i.hasAttribute("data-loading") || (!!i.getAttribute("src") && !i.complete)) ? null : pics;
}

/** Note the pictures in view once the screen on now has them all (looking for 4 s), for the next start's warmScreens.
 *  Returns a function that stops looking. */
export function rememberScreen(game: GameId, r: Route): () => void {
  const key = screenKey(r), t0 = performance.now();
  let timer = 0;
  const look = () => {
    const shown = drawnPictures();
    if (!shown) { if (performance.now() - t0 < 4000) timer = window.setTimeout(look, 250); return; }
    const pics: Pic[] = [];
    for (const img of shown) {
      const url = img.getAttribute("src");
      if (url && img.naturalWidth && !/^(data|blob):/i.test(url)) pics.push([img.dataset.pic ?? url, url]);
    }
    const seen = readSeen(game);
    if (pics.length) seen[key] = { at: Date.now(), pics: pics.slice(0, PICS_PER_SCREEN) };
    else delete seen[key];
    const kept = Object.fromEntries(Object.entries(seen).sort((a, b) => b[1].at - a[1].at).slice(0, SCREENS_KEPT));
    try { localStorage.setItem(seenKey(game), JSON.stringify(kept)); } catch { /* storage full */ }
  };
  timer = window.setTimeout(look, 400);
  return () => window.clearTimeout(timer);
}
