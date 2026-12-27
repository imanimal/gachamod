// Sharp character portraits. GameBanana's character icons are 32x32, which blurs at any real size. This looks the
// character up on the game's community wiki (lib/games.ts): an icon file when the wiki names them in a known pattern
// ("Agent Ellen Joe Icon.png"), else the character page's lead image, shown cropped to the face. When GameBanana and
// the wiki name someone differently ("Yanagi Tsukishiro" is "Tsukishiro Yanagi" there, "Soldier 0 Anby" is "Soldier 0 -
// Anby"), the wiki's search finds the page, kept only when its title has every word of the name. Lookups go in
// batches of up to 50 names per request, answers are kept 30 days (misses 3 days), so new characters and new
// pictures arrive on their own, and GameBanana's icon is the fallback. A picture the user picked for a character (lib/prefs.ts portraitPref) beats both.
// Settings, Online lookups can turn the lookups off (onlinePicturesPref): the saved answers (localStorage keys
// gm.portraits.<game>) still show and nothing is asked. Owner: skeleton.
import { useEffect, useState, useSyncExternalStore, type CSSProperties } from "react";
import type { GameId } from "./api";
import { gameMeta } from "./games";
import { artOf } from "./portraitArt";
import { onlinePicturesPref, portraitKey, portraitPref } from "./prefs";

export interface PortraitHit {
  src: string;
  /** a tall picture: show its top part (the face) */
  crop?: boolean;
  /** the share of the picture's height that is see-through above the art, cut off when drawn */
  top?: number;
}
/** v: the lookup's version. An answer from an older lookup is asked again (its picture stays up meanwhile), since a
 *  newer lookup may find a better one. */
type Cached = { at: number; hit: PortraitHit | null; v?: number };
const LOOKUP_VERSION = 7;

const DAY = 86_400_000;
const KEEP_HIT = 30 * DAY, KEEP_MISS = 3 * DAY;
const memory = new Map<GameId, Map<string, Cached>>();
const pending = new Map<GameId, Set<string>>();
const inflight = new Set<string>();
const subs = new Set<() => void>();
let version = 0;
const emit = () => { version++; subs.forEach((f) => f()); };

const norm = (s: string) => s.trim().toLowerCase();

function table(game: GameId): Map<string, Cached> {
  let t = memory.get(game);
  if (t) return t;
  t = new Map();
  try {
    const raw = localStorage.getItem(`gm.portraits.${game}`);
    if (raw) for (const [k, v] of Object.entries(JSON.parse(raw) as Record<string, Cached>)) t.set(k, v);
  } catch { /* storage off or bad */ }
  memory.set(game, t);
  return t;
}
function persist(game: GameId) {
  try { localStorage.setItem(`gm.portraits.${game}`, JSON.stringify(Object.fromEntries(table(game)))); } catch { /* storage full */ }
}
const fresh = (c: Cached | undefined) => !!c && (c.v ?? 1) >= LOOKUP_VERSION && Date.now() - c.at < (c.hit ? KEEP_HIT : KEEP_MISS);

/** The cached sharp portrait for a character, or undefined when not looked up yet (null when the wiki has none). */
export function cachedPortrait(game: GameId, name: string): PortraitHit | null | undefined {
  const c = table(game).get(norm(name));
  return c ? c.hit : undefined;
}

/** Ask for portraits; they arrive through usePortrait / subscribe. */
export function requestPortraits(game: GameId, names: string[]) {
  const meta = gameMeta(game);
  // Endfield's addresses need no lookup (portraitArt.ts)
  if (!meta.wiki || game === "ef" || !onlinePicturesPref.get()) return;
  const t = table(game);
  let set = pending.get(game);
  for (const n of names) {
    const k = norm(n);
    if (!k || fresh(t.get(k)) || inflight.has(`${game}:${k}`)) continue;
    if (!set) { set = new Set(); pending.set(game, set); }
    set.add(n.trim());
  }
  if (set?.size) schedule();
}

let timer = 0;
function schedule() {
  if (timer) return;
  timer = window.setTimeout(() => {
    timer = 0;
    // the saved switch is read first, so a lookup asked for at start-up can't slip past it
    void onlinePicturesPref.ready.then(() => {
      const on = onlinePicturesPref.get();
      for (const [game, names] of pending) {
        pending.delete(game);
        if (!on) continue;
        const list = [...names];
        for (let i = 0; i < list.length; i += 25) void lookup(game, list.slice(i, i + 25));
      }
    });
  }, 40);
}

interface WikiPage { title: string; missing?: string; imageinfo?: Array<{ thumburl?: string; url?: string; width?: number; height?: number; thumbwidth?: number; thumbheight?: number }>; thumbnail?: { source: string; width: number; height: number } }
interface WikiAnswer {
  query?: { pages?: Record<string, WikiPage>; normalized?: Array<{ from: string; to: string }>; redirects?: Array<{ from: string; to: string }>; search?: Array<{ title: string }> };
}

/** The words of a name, without punctuation: "Soldier 0 - Anby" gives soldier, 0, anby. */
const words = (s: string) => s.toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);
const GENDER = new Set(["female", "male", "f", "m"]);

async function wiki(api: string, params: Record<string, string>): Promise<WikiAnswer> {
  const q = new URLSearchParams({ action: "query", format: "json", origin: "*", ...params });
  const r = await fetch(`${api}?${q}`, { headers: { Accept: "application/json" }, signal: AbortSignal.timeout(20_000) });
  if (!r.ok) throw new Error(`wiki ${r.status}`);
  return (await r.json()) as WikiAnswer;
}

/** Map each asked title to the page the wiki answered with (through its normalising and redirects). */
function pagesByTitle(a: WikiAnswer): Map<string, WikiPage> {
  const pages = Object.values(a.query?.pages ?? {});
  const byTitle = new Map(pages.map((p) => [p.title, p]));
  const out = new Map<string, WikiPage>(byTitle);
  const hop = new Map<string, string>();
  for (const n of a.query?.normalized ?? []) hop.set(n.from, n.to);
  for (const n of a.query?.redirects ?? []) hop.set(n.from, n.to);
  for (const from of hop.keys()) {
    let to = from, guard = 0;
    while (hop.has(to) && guard++ < 4) to = hop.get(to)!;
    const p = byTitle.get(to);
    if (p) out.set(from, p);
  }
  return out;
}

/** Icon files in the wiki's own naming, by the wiki's title for each name (name to title). */
async function iconFiles(api: string, icons: string[], asked: Map<string, string>, found: Map<string, PortraitHit>) {
  const names = [...asked.keys()].filter((n) => !found.has(n));
  const titles = names.flatMap((n) => icons.map((p) => `File:${p.replace("{name}", asked.get(n)!)}`));
  for (let i = 0; i < titles.length; i += 50) {
    const part = titles.slice(i, i + 50);
    const a = await wiki(api, { titles: part.join("|"), prop: "imageinfo", iiprop: "url|size", iiurlwidth: "256" });
    const byTitle = pagesByTitle(a);
    for (const n of names) {
      if (found.has(n)) continue;
      for (const p of icons) {
        const page = byTitle.get(`File:${p.replace("{name}", asked.get(n)!)}`);
        const info = page && !("missing" in page) ? page.imageinfo?.[0] : undefined;
        const src = info?.thumburl ?? info?.url;
        if (src) { found.set(n, { src, crop: !!(info?.width && info.height && info.width / info.height < 0.8) }); break; }
      }
    }
  }
}

/** Pictures for characters by the wiki's title for each (name to title): 1. an icon file in the wiki's own naming,
 *  2. the page's lead image. An icon beats a lead image, also when the page lives under another title. */
async function pictures(api: string, icons: string[] | undefined, asked: Map<string, string>, found: Map<string, PortraitHit>) {
  if (icons?.length) await iconFiles(api, icons, asked, found);
  const rest = [...asked.keys()].filter((n) => !found.has(n));
  const lead = new Map<string, PortraitHit>();
  const moved = new Map<string, string>();
  for (let i = 0; i < rest.length; i += 50) {
    const part = rest.slice(i, i + 50);
    const a = await wiki(api, { titles: part.map((n) => asked.get(n)!).join("|"), prop: "pageimages", piprop: "thumbnail", pithumbsize: "640", redirects: "1" });
    const byTitle = pagesByTitle(a);
    for (const n of part) {
      const page = byTitle.get(asked.get(n)!);
      if (!page || "missing" in page) continue;
      const th = page.thumbnail;
      if (th?.source) lead.set(n, { src: th.source, crop: th.width / th.height < 0.85 });
      if (page.title !== asked.get(n)) moved.set(n, page.title);
    }
  }
  // "Orphie Magnusson" redirects to "Orphie Magnusson & Magus", and the icon is named after the page it lands on
  if (icons?.length && moved.size) await iconFiles(api, icons, moved, found);
  for (const [n, hit] of lead) if (!found.has(n)) found.set(n, hit);
}

/** The wiki's page title for a name it spells another way: the first search hit (not a subpage) that has every word. */
async function searchTitle(api: string, name: string): Promise<string | null> {
  // "Rover Female" and "Endministrator (F)" share one page with the other form
  const want = words(name).filter((w) => !GENDER.has(w));
  if (!want.length) return null;
  const a = await wiki(api, { list: "search", srsearch: want.join(" "), srnamespace: "0", srlimit: "5" });
  for (const { title } of a.query?.search ?? []) {
    if (title.includes("/")) continue;
    const have = new Set(words(title));
    if (want.every((w) => have.has(w))) return title;
  }
  return null;
}

/** How much of a picture's top is see-through, as a share of its height. Remielle Dan's icon starts 37 of 278 rows
 *  down while every other ZZZ icon's art reaches the top edge, so hers showed lower and smaller than the rest. 0 when
 *  the strip is a sliver, fills the whole top third, or the picture can't be read. */
async function emptyTop(src: string): Promise<number> {
  let timer = 0;
  try {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.src = src;
    await Promise.race([img.decode(), new Promise((_, no) => { timer = window.setTimeout(() => no(new Error("timeout")), 15_000); })]);
    const w = img.naturalWidth, h = img.naturalHeight, rows = Math.ceil(h / 3);
    if (!w || !h) return 0;
    const c = document.createElement("canvas");
    c.width = w; c.height = h;
    const g = c.getContext("2d", { willReadFrequently: true });
    if (!g) return 0;
    g.drawImage(img, 0, 0);
    const d = g.getImageData(0, 0, w, rows).data;
    for (let y = 0; y < rows; y++) {
      for (let x = 0; x < w; x++) if (d[(y * w + x) * 4 + 3]! > 40) return y / h >= 0.03 ? Math.round((y / h) * 1e4) / 1e4 : 0;
    }
    return 0;
  } catch {
    return 0; // the server doesn't allow reading the pixels, or it's slow: draw the picture as it is
  } finally {
    clearTimeout(timer);
  }
}

/** Protagonists GameBanana splits by form while the wiki's icon under the shared name shows both side by side: the
 *  wiki's name for each one's own icon. */
const ICON_AS: Partial<Record<GameId, Record<string, string>>> = {
  hsr: { caelus: "Caelus (Destruction)", stelle: "Stelle (Destruction)" },
  nte: { akane: "Akane Rin", "zero (f)": "Esper Zero", "zero (m)": "Esper Zero" },
};

async function lookup(game: GameId, names: string[]) {
  const meta = gameMeta(game).wiki;
  if (!meta) return;
  const api = meta.api ?? `https://${meta.host}/api.php`;
  const keys = names.map((n) => `${game}:${norm(n)}`);
  keys.forEach((k) => inflight.add(k));
  const t = table(game);
  const found = new Map<string, PortraitHit>();
  let ok = true;
  try {
    await pictures(api, meta.icons, new Map(names.map((n) => [n, ICON_AS[game]?.[norm(n)] ?? n])), found);
    // 3. names the wiki spells another way: find its page, then look again under that title
    const titles = new Map<string, string>();
    for (const n of names.filter((x) => !found.has(x))) {
      const title = await searchTitle(api, n);
      if (title && title !== n) titles.set(n, title);
    }
    if (titles.size) await pictures(api, meta.icons, titles, found);
    await Promise.all([...found.values()].map(async (hit) => { const top = await emptyTop(hit.src); if (top) hit.top = top; }));
  } catch (e) {
    ok = false; // offline or the wiki is down: ask again next time
    console.warn("portraits:", e);
  } finally {
    keys.forEach((k) => inflight.delete(k));
  }
  const now = Date.now();
  for (const n of names) {
    const hit = found.get(n) ?? null;
    if (hit || ok) t.set(norm(n), { at: now, hit, v: LOOKUP_VERSION });
  }
  persist(game);
  emit();
}

const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
/** Re-render when portraits arrive. */
export const usePortraitsVersion = () => useSyncExternalStore(subscribe, () => version);

/** Wiki pictures framed unlike the rest of their game's, cropped to one face: the file, the upload (`cb` in the
 *  address), the part to show and, for a picture of two, whose face. Sunbringer's ZZZ icon is head and shoulders where
 *  the others are close-ups, and WW's Rover icon has both Rovers. A new upload of the file changes its `cb`, so a crop
 *  never lands on a picture it wasn't made for. */
const REFRAME: Array<[file: string, upload: string, box: string, name?: string]> = [
  ["/Agent_Sunbringer_Icon.png/", "cb=20261023040945", "inset(12.8% 16.7% 15.8% 10.7%)"],
  ["/Resonator_Rover.png/", "cb=20240523011434", "inset(14% 32% 0% 0%)", "rover male"],
  ["/Resonator_Rover.png/", "cb=20240523011434", "inset(14% 0% 0% 32%)", "rover female"],
];

/** How to draw a wiki picture: a tall one shows its top part (the face), and see-through rows above the art are cut off
 *  so the art fills the frame like the others. */
function framing(hit: PortraitHit, name: string): CSSProperties | undefined {
  const box = REFRAME.find(([file, upload, , who]) => hit.src.includes(file) && hit.src.includes(upload) && (!who || who === norm(name)));
  if (box) return { objectViewBox: box[2] };
  if (!hit.crop && !hit.top) return undefined;
  const s: CSSProperties = {};
  if (hit.crop) s.objectPosition = "50% 8%";
  if (hit.top) s.objectViewBox = `inset(${(hit.top * 100).toFixed(2)}% 0% 0% 0%)`;
  return s;
}

/** One of three colours to stand behind a character's picture, always the same for the same name. Themes that draw one read
 *  it from [data-tone]. */
export const toneOf = (name: string): number => {
  let sum = 0;
  for (const c of name) sum = (sum * 31 + c.codePointAt(0)!) >>> 0;
  return sum % 3;
};

export interface PortraitPicture { src: string | null; style?: CSSProperties; sharp: boolean; next?: PortraitPicture }

/** The best picture for a character: the user's pick, a sharp wiki portrait, else `fallback` (GameBanana's icon).
 *  `style` goes on the <img> when `src` is shown. `big`: it is drawn larger than an icon is (about 72 px and up), so the large art comes
 *  first where a game has it. `next`: the one to show when `src` doesn't load. */
export function usePortrait(game: GameId | null | undefined, name: string | null | undefined, fallback?: string | null, big = false): PortraitPicture {
  // only this character's own answer draws it again, not every other one's
  const hit = useSyncExternalStore(subscribe, () => (game && name ? cachedPortrait(game, name) : undefined));
  const custom = portraitPref.use();
  const online = onlinePicturesPref.use();
  useEffect(() => { if (game && name && online) requestPortraits(game, [name]); }, [game, name, online]);
  if (!game || !name) return { src: fallback ?? null, sharp: false };
  const mine = custom[portraitKey(game, name)];
  if (mine) return { src: mine, sharp: true };
  const art = online ? artOf(game, name) : null, last: PortraitPicture = { src: fallback ?? null, sharp: false };
  const icon: PortraitPicture = hit ? { src: hit.src, style: framing(hit, name), sharp: true, next: last } : art?.small ? { src: art.small, sharp: true, next: last } : last;
  return big && art ? { src: art.big, style: BIG, sharp: true, next: icon } : icon;
}
/** In a round or a flat frame the large art shows its upper part. */
const BIG: CSSProperties = { objectPosition: "50% 8%" };

/** Look up many at once (a roster), so one request covers the screen. */
export function usePortraitBatch(game: GameId | null | undefined, names: string[]) {
  const key = names.join("|");
  const [, set] = useState(0);
  const online = onlinePicturesPref.use();
  useEffect(() => { if (game && names.length && online) requestPortraits(game, names); set((n) => n + 1); }, [game, key, online]); // eslint-disable-line react-hooks/exhaustive-deps
}

/** The picture for a character outside React (menus, prompts). */
export function portraitNow(game: GameId, name: string, fallback?: string | null, big = false): string | null {
  const mine = portraitPref.get()[portraitKey(game, name)];
  if (mine) return mine;
  const art = onlinePicturesPref.get() ? artOf(game, name) : null;
  return (big ? art?.big : null) ?? cachedPortrait(game, name)?.src ?? art?.small ?? fallback ?? null;
}
