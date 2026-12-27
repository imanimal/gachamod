// GameBanana mods gachamod doesn't have, for anyone and with no setting that brings them back: not in a list or a search, not by
// a link, not to download. Nothing on screen says that something is missing, and the numbers over the lists leave them out too.
// The backend refuses them as well (gacha-core blocked.rs, the same list and rule). A mod that is installed already stays: its
// files are the player's. Owner: BROWSE area.
const BLOCKED: ReadonlySet<number> = new Set([756968, 759425, 760666, 761321, 761592, 761928]);
/** Every mod for adults of these characters, new ones too: the game and the category on GameBanana, and the name for one that was
 *  filed somewhere else. */
const NO_ADULT = [{ game: 24145, category: 52708, name: /\balf\b/i }];

/** The ones the rule found so far: a list that leaves out the category still knows them by their number. */
const found = new Set<number>();
export const isBlocked = (modId: number | string | null | undefined): boolean => BLOCKED.has(Number(modId)) || found.has(Number(modId));

const PAGE = /\/(?:mods|Mod)\/(?:download\/)?(\d+)(?=$|[/?#])/;
/** A link to one of them, on GameBanana's site or its API. */
export const isBlockedLink = (url: string): boolean => isBlocked(PAGE.exec(url)?.[1]);

type Row = Record<string, unknown>;
const row = (x: unknown): Row | null => (x && typeof x === "object" && !Array.isArray(x) ? x as Row : null);
const idOf = (x: unknown): number => { const r = row(x); return Number(r?._idRow ?? r?.id ?? /\/cats\/(\d+)/.exec(String(r?._sProfileUrl ?? ""))?.[1]); };

/** Marked for adults in any way GameBanana says it, or in an answer that doesn't say. */
function forAdults(r: Row): boolean {
  const marks = [r._bHasContentRatings, r._bIsNsfw, r.nsfw], shown = r._sInitialVisibility, ratings = r._aContentRatings;
  if (marks.includes(true) || shown === "warn" || shown === "hide" || (ratings && Object.keys(ratings).length > 0)) return true;
  return marks.every((m) => m === undefined) && shown === undefined && ratings === undefined;
}
function byRule(r: Row): boolean {
  const category = idOf(r._aSubCategory ?? r._aCategory ?? r.category), game = idOf(r._aGame ?? r.game), name = String(r._sName ?? r.name ?? "");
  return NO_ADULT.some((n) => (category === n.category || (game === n.game && n.name.test(name))) && forAdults(r));
}

/** A record of one of them. Files, creators and tools have numbers of their own, so the number alone doesn't say: `mods`, when
 *  the question was about mods only. */
export function isBlockedRecord(x: unknown, mods = false): boolean {
  const r = row(x), id = Number(r?._idRow ?? r?.id);
  if (!r || !id) return false;
  const url = r._sProfileUrl ?? r.url, model = r._sModelName;
  if (!(typeof url === "string" ? Number(PAGE.exec(url)?.[1]) === id : typeof model === "string" ? model === "Mod" : mods)) return false;
  if (byRule(r)) found.add(id);
  return isBlocked(id);
}

/** An answer or a kept list without them. A list's own data then says how many went (`_nHidden`). */
export function withoutBlocked<T>(answer: T, mods = false): T {
  const walk = (x: unknown, deep: number): unknown => {
    if (!x || typeof x !== "object" || deep > 6) return x;
    if (Array.isArray(x)) return x.filter((y) => !isBlockedRecord(y, mods)).map((y) => walk(y, deep + 1));
    const out: Row = {};
    for (const [k, v] of Object.entries(x)) if (!isBlockedRecord(v, mods)) out[k] = walk(v, deep + 1);
    const before = (x as Row)._aRecords, meta = row(out._aMetadata);
    if (meta && Array.isArray(before)) { const gone = before.length - (out._aRecords as unknown[]).length; if (gone) out._aMetadata = { ...meta, _nHidden: gone }; }
    return out;
  };
  return walk(answer, 0) as T;
}
