// What the search over a character's page's list of characters (ModsScreen.tsx) matches: the name, the other names in
// crates/gacha-core/data/characters/<game>.json (short names, in-game file names, other languages: "Rina", "Anbi",
// "丽娜") and the name of a group the character is in ("Proxy" finds Wise and Belle, "Traveler" Aether and Lumine).
// Case, accents, spaces and punctuation don't count, so "ellenjoe" and "Ellen-Joe" find Ellen Joe. Owner: LIBRARY area.
import at from "../../../crates/gacha-core/data/characters/at.json";
import ef from "../../../crates/gacha-core/data/characters/ef.json";
import gi from "../../../crates/gacha-core/data/characters/gi.json";
import hi3 from "../../../crates/gacha-core/data/characters/hi3.json";
import hsr from "../../../crates/gacha-core/data/characters/hsr.json";
import nte from "../../../crates/gacha-core/data/characters/nte.json";
import pgr from "../../../crates/gacha-core/data/characters/pgr.json";
import sp from "../../../crates/gacha-core/data/characters/sp.json";
import ww from "../../../crates/gacha-core/data/characters/ww.json";
import zzz from "../../../crates/gacha-core/data/characters/zzz.json";
import { newCharacters, newCharactersTurn } from "../../lib/newCharacters";

interface NameFile { groups: Array<{ name: string; members: string[]; aka?: string[] }>; characters: Array<{ name: string; aka?: string[] }> }
const FILES: Record<string, NameFile> = { at, ef, gi, hi3, hsr, nte, pgr, sp, ww, zzz } as unknown as Record<string, NameFile>;

const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
/** Letters and digits only (aliases.rs `norm`), so spaces and punctuation never stop a match. */
const bare = (s: string) => fold(s).replace(/[^\p{L}\p{N}]/gu, "");

const byGame = new Map<string, Map<string, string[]>>();
let made = 0;
/** Every other name a game's characters go by, keyed by the bare name. */
function names(game: string): Map<string, string[]> {
  if (made !== newCharactersTurn()) { byGame.clear(); made = newCharactersTurn(); }
  let m = byGame.get(game);
  if (m) return m;
  m = new Map();
  const file = FILES[game];
  for (const c of [...(file?.characters ?? []), ...(newCharacters(game)?.names ?? [])]) m.set(bare(c.name), [...(c.aka ?? [])]);
  for (const g of file?.groups ?? []) {
    for (const who of g.members) {
      const k = bare(who);
      m.set(k, [...(m.get(k) ?? []), g.name, ...(g.aka ?? [])]);
    }
  }
  byGame.set(game, m);
  return m;
}

/** The names a character is found by: its own, then the other ones. */
export function searchNames(game: string, name: string): string[] {
  return [name, ...(names(game).get(bare(name)) ?? [])];
}

/** A test for a place in the list against what was typed, or null when nothing is typed: true when every word typed
 *  is in one of `texts` (a character's searchNames, a type's label and tip). */
export function placeMatcher(query: string): ((texts: string[]) => boolean) | null {
  const words = fold(query).split(/\s+/).map(bare).filter(Boolean);
  if (!words.length) return null;
  const fits = (s: string) => { const b = bare(s); return words.every((w) => b.includes(w)); };
  return (texts) => texts.some(fits);
}
