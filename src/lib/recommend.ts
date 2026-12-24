// "For you" and Surprise me: GameBanana mods you don't have yet that fit what you do have. It reads the library
// (which characters you collect mods for, whose mods you keep) and GameBanana's public lists; nothing is sent
// anywhere. Owner: BROWSE area.
//
// Candidates (`gatherPicks`): the game's most liked mods of the last 30 days, the newest and the all-time best for the
// 4 characters you have the most mods for, and new mods by creators you follow or favourite. Each gets (`rankPicks`)
//
//   score = quality * (0.5 + character) * (1 + 0.6 * creator) * type * rarer
//
// quality is the Trending score (1 = the top fifth for its age, capped at 2.5); character is how many of your
// mods are for its character (enabled ones count double) against your top character, 0 to 1; creator is 1 for
// creators you follow or favourite and 0.6 for creators whose mods you have; type favours outfits (recolors 0.55,
// tools 0.5). With an empty library it comes down to quality. Mods you have, removed before, hid, or by blocked
// creators never show, and each further pick for the same character or creator counts 18% less so one favourite
// doesn't fill the list.
//
// rarer is what Not interested teaches: every mod you hid takes some off the ones like it (same character, creator or
// type, `RARER`), the next one less than the one before, down to a floor. A character or creator you have mods of (or
// follow) has a higher floor, and one that would be in the list without the hiding keeps its best pick in it, so hiding
// never wipes out what you collect. Showing a mod again takes its part back.
import { errorEnglish, errorText, library, type GameId, type ModEntry } from "./api";
import { hideFromAi, type AiTask } from "./ai";
import { characterList, hqBar, hqScore, isAbort, listByCreators, listMods, modCards, type GbCard, type GbKind, type HqBar } from "./gamebanana";
import { creatorsPref, hiddenModsPref, hiddenTraitsPref, type HiddenTraits } from "./prefs";
import { adultView } from "./adult";
import { allGames, currentGame, currentRoute, go } from "./store";
import { toast } from "../ui/toast";
import { t } from "./i18n";

export interface Taste {
  /** Character (lower case) to weight. */
  chars: Map<string, number>;
  /** Creator names (lower case) whose mods are in the library. */
  makers: Set<string>;
  /** GameBanana ids installed now, and ones removed before. */
  have: Set<number>;
  gone: Set<number>;
  mods: ModEntry[];
}

const KIND_WEIGHT: Record<GbKind, number> = { outfit: 1, texture: 0.55, weapon: 0.6, tool: 0.5, ui: 0.5, other: 0.45 };

async function taste(game: GameId): Promise<Taste> {
  const [mods, archived] = await Promise.all([
    library.list(game).catch(() => [] as ModEntry[]),
    library.archive(game).catch(() => []),
  ]);
  const me: Taste = { chars: new Map(), makers: new Set(), have: new Set(), gone: new Set(), mods };
  for (const m of mods) {
    if (m.character) { const k = m.character.toLowerCase(); me.chars.set(k, (me.chars.get(k) ?? 0) + (m.enabled ? 2 : 1) + (m.favorite ? 1 : 0)); }
    if (m.source?.submitter) me.makers.add(m.source.submitter.toLowerCase());
    if (m.source?.modId) me.have.add(m.source.modId);
  }
  for (const a of Array.isArray(archived) ? archived : []) if (a?.source?.modId) me.gone.add(a.source.modId);
  return me;
}

// ── what Not interested teaches ──

/** How many of a game's hidden mods there are for each character (lower case), creator and type. */
export interface Dislikes { n: number; chars: Map<string, number>; creators: Map<number, number>; kinds: Map<GbKind, number> }

/** `hidden`: the ids hidden now. One without traits (not looked up yet) teaches nothing. */
export function dislikesOf(hidden: number[], traits: Record<string, HiddenTraits>, gbGameId: number): Dislikes {
  const no: Dislikes = { n: 0, chars: new Map(), creators: new Map(), kinds: new Map() };
  const add = <K>(m: Map<K, number>, k: K) => m.set(k, (m.get(k) ?? 0) + 1);
  for (const id of new Set(hidden)) {
    const x = traits[String(id)];
    if (!x || x.game !== gbGameId) continue;
    no.n++;
    if (x.character) add(no.chars, x.character.toLowerCase());
    if (x.creator) add(no.creators, x.creator);
    add(no.kinds, x.kind);
  }
  return no;
}

/** What's left of a score after each hidden mod like it, and the least that stays: `mine` for a character or creator
 *  you have mods of or follow. A type is broad (most mods are outfits), so it goes slowly and not far. */
const RARER = { character: { each: 0.62, floor: 0.06, mine: 0.4 }, creator: { each: 0.55, floor: 0.06, mine: 0.4 }, kind: { each: 0.88, floor: 0.45, mine: 0.45 } };
const rarer = (r: { each: number; floor: number; mine: number }, n: number, mine: boolean) => {
  const floor = mine ? r.mine : r.floor;
  return floor + (1 - floor) * r.each ** n;
};

// ── the picks ──

export interface PickPool {
  gbGameId: number;
  cards: GbCard[];
  me: Taste;
  /** Creators you follow, favourite or prioritize. */
  liked: number[];
  bar: Pick<HqBar, "bar" | "median">;
}

/** The mods to pick from, and what the picks go by. Throws only when GameBanana can't be reached at all. */
export async function gatherPicks(game: GameId, signal?: AbortSignal): Promise<PickPool | null> {
  const gs = allGames().find((g) => g.id === game);
  if (!gs?.gamebananaId) return null;
  const gbGameId = gs.gamebananaId;
  const [me] = await Promise.all([taste(game), learnHidden(signal)]);
  const creators = creatorsPref.get();
  const liked = Object.values(creators).filter((c) => (c.sub || c.fav || c.prio) && !c.blocked).map((c) => c.id);
  const top = [...me.chars.entries()].sort((a, b) => b[1] - a[1]);
  const cats = await characterList(game).catch(() => []);

  const lists: Array<Promise<GbCard[]>> = [
    listMods({ gbGameId, page: 1, perPage: 50, sort: "month", signal }).then((r) => r.items),
    listMods({ gbGameId, page: 2, perPage: 50, sort: "month", signal }).then((r) => r.items),
  ];
  for (const [name] of top.slice(0, 4)) {
    const cat = cats.find((c) => c.name.toLowerCase() === name);
    if (!cat) continue;
    lists.push(listMods({ gbGameId, page: 1, perPage: 30, sort: "newest", categoryId: cat.id, signal }).then((r) => r.items));
    lists.push(listMods({ gbGameId, page: 1, perPage: 30, sort: "likes", categoryId: cat.id, signal }).then((r) => r.items));
  }
  if (liked.length) lists.push(listByCreators(liked.slice(0, 20), { gbGameId, sort: "newest", signal }).then((r) => r.items));
  const got = await Promise.allSettled(lists);
  const aborted = got.find((g) => g.status === "rejected" && isAbort(g.reason));
  if (aborted) throw (aborted as PromiseRejectedResult).reason;
  if (got.every((g) => g.status === "rejected")) throw (got[0] as PromiseRejectedResult).reason;

  const seen = new Set<number>();
  const cards = got.flatMap((g) => (g.status === "fulfilled" ? g.value : [])).filter((c) => {
    if (seen.has(c.id)) return false;
    seen.add(c.id);
    return !me.have.has(c.id) && !me.gone.has(c.id);
  });
  const bar = await hqBar(gbGameId, signal).catch((e) => { if (isAbort(e)) throw e; return { bar: 300, median: 120 }; });
  return { gbGameId, cards, me, liked, bar };
}

/** Looks up what the mods hidden before traits were kept are, once each. Without an answer they teach nothing yet. */
async function learnHidden(signal?: AbortSignal): Promise<void> {
  await Promise.all([hiddenModsPref.ready, hiddenTraitsPref.ready]);
  const fresh = hiddenModsPref.get().filter((id) => !hiddenTraitsPref.get()[String(id)]);
  if (!fresh.length) return;
  const cards = await modCards(fresh, signal).catch((e) => { if (isAbort(e)) throw e; return null; });
  if (!cards) return;
  const by = new Map(cards.map((c) => [c.id, c]));
  const next = { ...hiddenTraitsPref.get() };
  // a mod that's gone from GameBanana gets an empty entry, so it isn't asked for again
  for (const id of fresh) { const c = by.get(id); next[String(id)] = c ? traitsOf(c, c.game?.id ?? 0) : { game: 0, character: null, creator: null, kind: "other" }; }
  await hiddenTraitsPref.set(next);
}

export const traitsOf = (c: Pick<GbCard, "character" | "submitter" | "kind">, gbGameId: number): HiddenTraits =>
  ({ game: gbGameId, character: c.character, creator: c.submitter?.id ?? null, kind: c.kind ?? "outfit" });

/** The best of the pool, best first. `first`: picks already on screen, which keep their places at the front. */
export function rankPicks(pool: PickPool, no: Dislikes, opts: { limit: number; first?: GbCard[]; now?: number }): GbCard[] {
  const { me, liked, bar } = pool;
  const now = opts.now ?? Date.now() / 1000;
  const maxChar = Math.max(1, ...me.chars.values());
  const charOf = (c: GbCard) => c.character?.toLowerCase() ?? null;
  const myChar = (c: GbCard) => { const k = charOf(c); return k !== null && me.chars.has(k); };
  const myCreator = (c: GbCard) => !!c.submitter && (liked.includes(c.submitter.id) || me.makers.has(c.submitter.name.toLowerCase()));
  const base = new Map(pool.cards.map((c) => {
    const quality = Math.min(2.5, hqScore(c, bar, null, now));
    const character = (me.chars.get(charOf(c) ?? "") ?? 0) / maxChar;
    const creator = c.submitter && liked.includes(c.submitter.id) ? 1 : myCreator(c) ? 0.6 : 0;
    return [c, quality * (0.5 + character) * (1 + 0.6 * creator) * KIND_WEIGHT[c.kind ?? "outfit"]];
  }));
  const taught = (c: GbCard) => base.get(c)!
    * rarer(RARER.character, no.chars.get(charOf(c) ?? "") ?? 0, myChar(c))
    * rarer(RARER.creator, (c.submitter && no.creators.get(c.submitter.id)) || 0, myCreator(c))
    * rarer(RARER.kind, no.kinds.get(c.kind ?? "outfit") ?? 0, false);

  const front = (opts.first ?? []).filter((c) => base.has(c));
  const out = spread(pool.cards, no.n ? taught : (c) => base.get(c)!, front, opts.limit);
  if (!no.n) return out;

  // a character or creator you have that would be here without the hiding keeps its best pick, in place of the last one
  // nobody needs
  const keys = (c: GbCard) => [myChar(c) ? `c:${charOf(c)}` : "", myCreator(c) ? `m:${c.submitter!.id}` : ""].filter(Boolean);
  const count = new Map<string, number>();
  for (const c of out) for (const k of keys(c)) count.set(k, (count.get(k) ?? 0) + 1);
  const wanted = new Set(spread(pool.cards, (c) => base.get(c)!, front, opts.limit).flatMap(keys));
  for (const k of wanted) {
    if (count.get(k)) continue;
    const best = pool.cards.filter((c) => !out.includes(c) && keys(c).includes(k)).sort((a, b) => taught(b) - taught(a))[0];
    if (!best) continue;
    if (out.length >= opts.limit) {
      let i = out.length - 1;
      while (i >= front.length && keys(out[i]!).some((x) => wanted.has(x) && (count.get(x) ?? 0) < 2)) i--;
      if (i < front.length) break;
      for (const x of keys(out[i]!)) count.set(x, (count.get(x) ?? 0) - 1);
      out.splice(i, 1);
    }
    out.push(best);
    for (const x of keys(best)) count.set(x, (count.get(x) ?? 0) + 1);
  }
  return out;
}

/** The highest scores first, spread out: each further mod for the same character or by the same creator counts 18% less. */
function spread(cards: GbCard[], score: (c: GbCard) => number, front: GbCard[], limit: number): GbCard[] {
  const out: GbCard[] = [];
  const perChar = new Map<string, number>(), perMaker = new Map<number, number>();
  const take = (c: GbCard) => {
    out.push(c);
    if (c.character) perChar.set(c.character, (perChar.get(c.character) ?? 0) + 1);
    if (c.submitter) perMaker.set(c.submitter.id, (perMaker.get(c.submitter.id) ?? 0) + 1);
  };
  front.slice(0, limit).forEach(take);
  const left = cards.filter((c) => !front.includes(c)).map((c) => ({ c, score: score(c) })).sort((a, b) => b.score - a.score);
  while (left.length && out.length < limit) {
    let best = 0, bestScore = -1;
    for (let i = 0; i < Math.min(left.length, 60); i++) {
      const { c, score: own } = left[i]!;
      const n = (c.character ? perChar.get(c.character) ?? 0 : 0) + (c.submitter ? perMaker.get(c.submitter.id) ?? 0 : 0);
      const s = own * 0.82 ** n;
      if (s > bestScore) { best = i; bestScore = s; }
    }
    take(left.splice(best, 1)[0]!.c);
  }
  return out;
}

/** What Not interested has taught for a game, now. */
export const dislikesNow = (gbGameId: number) => dislikesOf(hiddenModsPref.get(), hiddenTraitsPref.get(), gbGameId);

/** The pool without what the settings leave out now: mods you hid, blocked creators, mods for adults set to Hide. */
export function allowedPicks(pool: PickPool): PickPool {
  const hidden = new Set(hiddenModsPref.get()), creators = creatorsPref.get();
  return { ...pool, cards: pool.cards.filter((c) => !hidden.has(c.id) && !(c.submitter && creators[String(c.submitter.id)]?.blocked) && adultView(c) !== "hide") };
}

/** Mods you don't have that fit your library, best first. Throws only when GameBanana can't be reached at all. */
export async function recommend(game: GameId, opts: { limit?: number; signal?: AbortSignal } = {}): Promise<GbCard[]> {
  const pool = await gatherPicks(game, opts.signal);
  return pool ? rankPicks(allowedPicks(pool), dislikesNow(pool.gbGameId), { limit: opts.limit ?? 40 }) : [];
}

const surprised: number[] = [];

/** Open a mod you don't have that suits your library: one of the best 25 "For you" picks, better ones more likely,
 *  not one it showed you lately. Returns it, or null (a toast says why). */
export async function surpriseMe(game?: GameId | null): Promise<GbCard | null> {
  const g = game ?? currentGame()?.id;
  if (!g) return null;
  let recs: GbCard[];
  try { recs = await recommend(g, { limit: 40 }); } catch (e) {
    // an error that already names GameBanana says it alone ("GameBanana answered with an error")
    const text = /GameBanana/i.test(errorEnglish(e)) ? errorText(e) : t("Couldn't reach GameBanana: {error}", { error: errorText(e) });
    toast(text, true, { label: t("Try again"), run: () => void surpriseMe(g) });
    return null;
  }
  let pool = recs.filter((c) => !surprised.includes(c.id)).slice(0, 25);
  if (!pool.length && recs.length) { surprised.length = 0; pool = recs.slice(0, 25); }
  if (!pool.length) { toast(t("Nothing new to suggest right now")); return null; }
  const weights = pool.map((_, i) => 1 / (1 + i * 0.15));
  let r = Math.random() * weights.reduce((a, b) => a + b, 0);
  let pick = pool[pool.length - 1]!;
  for (let i = 0; i < pool.length; i++) { r -= weights[i]!; if (r <= 0) { pick = pool[i]!; break; } }
  surprised.push(pick.id);
  if (surprised.length > 30) surprised.shift();
  go({ ...currentRoute(), modId: pick.id });
  return pick;
}

/** A task for the chatbot: suggest mods from what the library holds (AiHost builds the prompt). */
export async function ideasTask(game: GameId): Promise<AiTask> {
  const me = await taste(game);
  const chars = [...me.chars.entries()].sort((a, b) => b[1] - a[1]).slice(0, 12)
    .map(([k, n]) => `${me.mods.find((m) => m.character?.toLowerCase() === k)?.character ?? k} (${n})`);
  const makers = [...me.makers].slice(0, 15);
  // adult mods' names stay out (lib/ai.ts)
  const names = me.mods.filter((m) => !hideFromAi(m)).slice(0, 40).map((m) => m.name);
  const detail = [
    chars.length ? `Characters I have the most mods for (weight): ${chars.join(", ")}.` : "I don't have any mods yet.",
    makers.length ? `Creators whose mods I keep: ${makers.join(", ")}.` : "",
    names.length ? `Some of my mods: ${names.join("; ")}.` : "",
  ].filter(Boolean).join("\n");
  return { kind: "recommend", title: t("Mod ideas"), game, detail };
}
