// Official in-game outfits (crates/gacha-core/data/characters/outfits.json, shared with Rust's outfits.rs). A mod
// made for an outfit replaces that outfit's model, so it only shows while the character wears it in game. The library
// gets each mod's outfit from Rust (`ModEntry.outfit`: the user's pick, then the ini hashes, then the names); Browse
// has only a GameBanana name, so `outfitFromName` reads that with the same rules as outfits.rs `by_name`.
import data from "../../crates/gacha-core/data/characters/outfits.json";
import type { GameId, ModEntry } from "./api";
import { newCharacters, newCharactersTurn } from "./newCharacters";

export interface Outfit { id: string; name: string; since?: string | null; aka?: string[] }
interface Wardrobe { character: string; outfits: Outfit[] }

/** What a mod's sidecar keeps when the user says it is for the character's usual look. */
export const USUAL_LOOK = "default";

const GAMES = (data as unknown as { games: Record<string, Wardrobe[]> }).games;

/** Letters and digits only, lower case: "Hu-Tao" -> "hutao" (aliases.rs `norm`). */
const norm = (s: string) => s.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

const byGame = new Map<string, Map<string, Wardrobe>>();
let made = 0;
function wardrobes(game: GameId): Map<string, Wardrobe> {
  if (made !== newCharactersTurn()) { byGame.clear(); made = newCharactersTurn(); }
  let m = byGame.get(game);
  if (!m) {
    m = new Map();
    for (const w of [...(GAMES[game] ?? []), ...(newCharacters(game)?.outfits ?? [])]) m.set(norm(w.character), w);
    byGame.set(game, m);
  }
  return m;
}

/** A character's official outfits (empty for most). */
export function outfitsOf(game: GameId, character: string | null | undefined): Outfit[] {
  return character ? wardrobes(game).get(norm(character))?.outfits ?? [] : [];
}

/** The outfit with this id: the character's own first, then any character's in the game (a name the UI spells
 *  differently from the data). */
export function findOutfit(game: GameId, character: string | null | undefined, id: string | null | undefined): Outfit | null {
  if (!id || id === USUAL_LOOK) return null;
  const own = outfitsOf(game, character).find((o) => o.id === id);
  if (own) return own;
  for (const w of wardrobes(game).values()) { const o = w.outfits.find((x) => x.id === id); if (o) return o; }
  return null;
}

/** The outfit a library mod needs equipped, or null for the usual look. */
export const modOutfit = (mod: Pick<ModEntry, "game" | "character" | "outfit">): Outfit | null => findOutfit(mod.game, mod.character, mod.outfit);

// ── a character's page: one tab for the usual outfit, then one per official outfit ──

/** The tabs on a character's page after the usual outfit's: each official outfit, then any outfit a mod is set to
 *  that the character's list lacks (a pick made under another name). Empty for a character with only the usual look,
 *  whose page has no tabs. */
export function skinTabsOf(game: GameId, character: string | null | undefined, mods: Array<Pick<ModEntry, "outfit">>): Outfit[] {
  const tabs = [...outfitsOf(game, character)];
  for (const m of mods) {
    if (!m.outfit || m.outfit === USUAL_LOOK || tabs.some((o) => o.id === m.outfit)) continue;
    const o = findOutfit(game, character, m.outfit);
    if (o) tabs.push(o);
  }
  return tabs;
}

/** The tab a mod is listed under: its outfit's, or the usual outfit's (USUAL_LOOK). A mod made for the usual look and
 *  an outfit both has no outfit (outfits.rs `for_mod`), so it is under the usual one, and so is one whose outfit has
 *  no tab. */
export function skinOf(mod: Pick<ModEntry, "outfit">, tabs: Outfit[]): string {
  return mod.outfit && tabs.some((o) => o.id === mod.outfit) ? mod.outfit : USUAL_LOOK;
}

/** What a drop on `character`'s tab for `outfit` (USUAL_LOOK for Default) changes on a mod (screens/library/drops.ts),
 *  or null when it is under that tab already: the outfit as the user's pick, and the character when the mod was
 *  someone else's. Undo writes back the old values: the old pick, or "" so gachamod finds the outfit again. */
export function outfitDropPatch(m: Pick<ModEntry, "character" | "outfit" | "outfitSet">, character: string, outfit: string): { outfit: string; character?: string } | null {
  const mine = (m.character ?? "").toLowerCase() === character.toLowerCase();
  if (mine && (m.outfit ?? USUAL_LOOK) === outfit) return null;
  return mine ? { outfit } : { character, outfit };
}

/** The tab a route's `outfit` picks: that outfit's when it has a tab, else the usual outfit's. */
export function pickedSkin(outfit: string | null | undefined, tabs: Outfit[]): string {
  return outfit && tabs.some((o) => o.id === outfit) ? outfit : USUAL_LOOK;
}

// ── names (the same rules as outfits.rs) ──

/** Words of a name, split at anything that isn't a letter or digit and where a lower case letter meets an upper
 *  case one ("JeanSea_v2" -> jean, sea, v2), apostrophes dropped first (aliases.rs `tokens`). */
export function words(s: string): string[] {
  const chars = [...s.replace(/['’]/g, "")];
  const out: string[] = [];
  let cur: string[] = [];
  const flush = () => { if (cur.length) { out.push(cur.join("").toLowerCase()); cur = []; } };
  const alnum = (c: string) => /[\p{L}\p{N}]/u.test(c);
  const upper = (c: string) => c !== c.toLowerCase() && c === c.toUpperCase();
  const lower = (c: string) => c !== c.toUpperCase() && c === c.toLowerCase();
  const digit = (c: string) => /\p{N}/u.test(c);
  chars.forEach((c, i) => {
    if (!alnum(c)) { flush(); return; }
    const p = cur[cur.length - 1];
    if (p !== undefined) {
      if (upper(c) && (lower(p) || digit(p))) flush();
      else if (lower(c) && upper(p) && cur.length >= 2 && upper(cur[cur.length - 2]!) && chars[i + 1] !== undefined && lower(chars[i + 1]!)) {
        const last = cur.pop()!;
        flush();
        cur.push(last);
      }
    }
    cur.push(c);
  });
  flush();
  return out;
}

const SEPARATORS = new Set(["over", "on", "as", "to", "for", "into", "replace", "replaces", "replacing"]);
const USUAL = new Set(["default", "base", "original", "vanilla"]);

/** A name without what it adds with "+" or "&": "Yixuan (+Trails of Ink)" has that outfit too, beside the usual one. */
const withoutExtras = (s: string) => s.replace(/[+&][^()[\]|]*/g, " ");

/** The outfit some names point at, if exactly one: an outfit's name or other name as whole words, only what comes
 *  after "over", "on", "for" ... counting, and nothing when a name says "default" or "base". */
export function outfitFromNames(outfits: Outfit[], hints: string[]): Outfit | null {
  const phrases = outfits.flatMap((o, i) => [o.name, ...(o.aka ?? [])].map((p) => ({ i, w: words(p), n: norm(p.replace(/['’]/g, "")) })))
    .filter((p) => p.w.length > 0);
  const found = new Set<number>();
  for (const hint of hints.map(withoutExtras)) {
    const toks = words(hint);
    if (!toks.length) continue;
    if (toks.some((t) => USUAL.has(t))) return null;
    const hits: { i: number; s: number; e: number }[] = [];
    for (const p of phrases) {
      for (let s = 0; s + p.w.length <= toks.length; s++) {
        if (p.w.every((w, k) => toks[s + k] === w)) hits.push({ i: p.i, s, e: s + p.w.length });
      }
    }
    const covered = (j: number) => hits.some((h) => j >= h.s && j < h.e);
    let sep = -1;
    toks.forEach((t, j) => { if (SEPARATORS.has(t) && !covered(j)) sep = j; });
    if (sep >= 0) { for (const h of hits) if (h.s > sep) found.add(h.i); continue; }
    for (const h of hits) found.add(h.i);
    const hn = norm(hint.replace(/['’]/g, ""));
    for (const p of phrases) if (p.n.length >= 8 && hn.includes(p.n)) found.add(p.i);
  }
  return found.size === 1 ? outfits[[...found][0]!] ?? null : null;
}

/** The outfit a GameBanana mod's name points at, for Browse (no hashes there). */
export function outfitFromName(game: GameId, character: string | null | undefined, name: string): Outfit | null {
  const list = outfitsOf(game, character);
  return list.length ? outfitFromNames(list, [name]) : null;
}
