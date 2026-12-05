// How the search at the top of Settings matches. menuSearch.ts runs it on the real lists and the tests on lists read
// from settingsSearch.ts: each page's panels and single settings are scored the way the global search scores them
// (lib/search.ts scoreCommand: words in any order, prefixes, one typo in a word of 4+ letters, filler words passed
// over), and only the close ones stay. A search that finds nothing gets the pages whose words look most like it. It
// matches whatever is folded away (a page's Advanced settings, the Advanced group of pages), and foldsFor says what a
// route to a match opens on the way. No app state here, so the tests can load it.
import { scoreCommand, words } from "../../lib/search";

/** A page: `group` is the group it's listed under. */
export interface MatchPage { id: string; label: string; keywords?: string; group?: string }
/** A panel: `more` when it sits under its page's "Advanced settings". */
export interface MatchPanel { id: string; page: string; label: string; keywords: string; more?: boolean }
/** A single setting: [row id, panel id, title, keywords]. */
export type MatchRow = readonly [string, string, string, string, ...unknown[]];
/** One place the search looks (Settings, Mods' Problems tab). `where` is the place's name, which matches too. */
export interface MatchMenu { id: string; where: string; pages: MatchPage[]; panels: MatchPanel[]; rows?: readonly MatchRow[] }
/** A page with the panels on it that matched, in page order, and the single settings in them that matched best. */
export interface MatchHit { menu: string; page: string; panels: string[]; rows: string[]; score: number }

/** At most this many panels draw at once, so a one-letter search doesn't build every page. */
const MAX_PANELS = 12;
/** A panel stays when it scores at least this share of the best one, so one typo that also looks like a word in other
 *  panels doesn't bring them all in. */
const KEEP = 0.5;
/** How alike (shared letter pairs, 0 to 1) a page's words must be to a search for it to count as close. */
const CLOSE = 0.4;

/** Pages with matching panels, best first. `skip` leaves out a panel or row (AI ones while AI is off). */
export function matchMenus(query: string, menus: MatchMenu[], skip?: (id: string) => boolean): MatchHit[] {
  if (!query.trim()) return [];
  const hits: Array<{ menu: string; page: string; panel: string; rows: string[]; score: number; order: number }> = [];
  menus.forEach((m, mi) => {
    for (const page of m.pages) {
      const pageScore = scoreCommand(query, { title: page.label, keywords: page.keywords, where: m.where });
      m.panels.forEach((s, si) => {
        if (s.page !== page.id || skip?.(s.id)) return;
        const own = Math.max(pageScore, scoreCommand(query, { title: s.label, keywords: s.keywords, where: `${m.where} ${page.label}` }));
        let score = own;
        const rows: string[] = [];
        for (const [id, panel, title, keywords] of m.rows ?? []) {
          if (panel !== s.id || skip?.(id)) continue;
          const r = scoreCommand(query, { title, keywords, where: s.label });
          if (!r) continue;
          // a row lights up when it matches at least as well as its panel or page does
          if (r >= own && !rows.includes(id)) rows.push(id);
          score = Math.max(score, r);
        }
        if (score > 0) hits.push({ menu: m.id, page: page.id, panel: s.id, rows, score, order: mi * 1000 + si });
      });
    }
  });
  if (!hits.length) return [];
  const best = Math.max(...hits.map((h) => h.score));
  const kept = hits.filter((h) => h.score >= best * KEEP).sort((a, b) => b.score - a.score).slice(0, MAX_PANELS);
  const out: Array<MatchHit & { order: number }> = [];
  for (const h of kept.sort((a, b) => a.order - b.order)) {
    let f = out.find((x) => x.menu === h.menu && x.page === h.page);
    if (!f) out.push(f = { menu: h.menu, page: h.page, panels: [], rows: [], score: h.score, order: h.order });
    f.panels.push(h.panel);
    f.rows.push(...h.rows.filter((r) => !f!.rows.includes(r)));
    f.score = Math.max(f.score, h.score);
  }
  out.sort((a, b) => b.score - a.score || a.order - b.order);
  return out.map(({ order: _, ...f }) => f);
}

/** Where a page, panel or single setting is, and what a route to it opens on the way: `group` when its page is in the
 *  group that starts closed (`fold`, "Advanced"), `more` when its panel sits under the page's "Advanced settings". A
 *  page itself never needs its Advanced settings open. Undefined for an id the menu doesn't have. */
export function foldsFor(id: string, menu: MatchMenu, fold: string): { page: string; group: boolean; more: boolean } | undefined {
  const isPage = menu.pages.some((p) => p.id === id);
  const panel = isPage ? undefined : menu.panels.find((p) => p.id === (menu.rows?.find((r) => r[0] === id)?.[1] ?? id));
  const page = menu.pages.find((p) => p.id === (isPage ? id : panel?.page));
  if (!page) return undefined;
  return { page: page.id, group: page.group === fold, more: !!panel?.more };
}

/** The letter pairs in a word ("menu": me, en, nu). */
function pairs(w: string): Set<string> {
  const out = new Set<string>();
  for (let i = 0; i < w.length - 1; i++) out.add(w.slice(i, i + 2));
  return out;
}

/** How alike two words are by the letter pairs they share, 0 to 1. */
function alike(a: string, b: string): number {
  if (a === b) return 1;
  const pa = pairs(a), pb = pairs(b);
  if (!pa.size || !pb.size) return 0;
  let n = 0;
  for (const p of pa) if (pb.has(p)) n++;
  return (2 * n) / (pa.size + pb.size);
}

/** For a search that found nothing: up to `n` pages whose words look most like it, closest first. None when nothing
 *  is close. */
export function closestPages(query: string, menu: MatchMenu, n = 2): string[] {
  const qs = words(query).filter((w) => w.length >= 2);
  if (!qs.length) return [];
  const scored = menu.pages.map((p) => {
    const text = [p.label, p.keywords ?? ""];
    for (const s of menu.panels) {
      if (s.page !== p.id) continue;
      text.push(s.label, s.keywords);
      for (const r of menu.rows ?? []) if (r[1] === s.id) text.push(r[2], r[3]);
    }
    const ws = [...new Set(words(text.join(" ")))];
    const like = qs.reduce((sum, q) => sum + Math.max(0, ...ws.map((w) => alike(q, w))), 0) / qs.length;
    return { id: p.id, like };
  });
  return scored.filter((s) => s.like >= CLOSE).sort((a, b) => b.like - a.like).slice(0, n).map((s) => s.id);
}
