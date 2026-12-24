// Which mods the Keys tab of the menu over the game lists, and under which heading (OverlayKeys.tsx). The rule: a mod
// that is on can never be missing. Who is on screen only decides who comes first. Owner: INGAME area.
import type { LiveInfo, ModEntry, ModKeyList } from "../../lib/api";

const low = (s: string | null | undefined) => (s ?? "").toLowerCase();

/** The characters the game shows now, the one that came on screen last first. Empty while the game is closed, shows
 *  nobody, or saves so rarely that its answer may be old (LiveInfo.onScreenSure). */
export function hereNow(info: LiveInfo | null): string[] {
  if (!info?.running || !info.onScreenSure) return [];
  return [...(info.onScreen ?? []).flatMap((n) => info.groups.find((g) => g.group === n)?.character ?? []), ...(info.others ?? [])];
}

/** An older answer than this says nothing any more: the game may have been started again since. */
const OLD_MS = 3_600_000;

/** While the game can't say who is on screen now: who was, and when it said so (Unix ms). Null when `hereNow` is right,
 *  or there is no answer worth showing. */
export function hereBefore(info: LiveInfo | null, now = Date.now()): { names: string[]; at: number } | null {
  if (!info?.running || info.onScreenSure || !info.onScreenAt || now - info.onScreenAt > OLD_MS) return null;
  const names = hereNow({ ...info, onScreenSure: true });
  return names.length ? { names, at: info.onScreenAt } : null;
}

/** The mods in two parts: the ones of the characters on screen, and every other one. No mod is dropped: one whose
 *  character the game can't tell is in the second part. */
export function keyParts<T extends { character: string | null }>(mods: T[], here: string[]): { here: T[]; also: T[] } {
  const names = new Set(here.map(low));
  const at = (m: T) => !!m.character && names.has(low(m.character));
  return { here: mods.filter(at), also: mods.filter((m) => !at(m)) };
}

/** Mods that are on but have no key to list: a search that finds one says so instead of finding nothing. */
export interface Keyless { modId: string; name: string; character: string | null }
export function keylessOf(mods: ModEntry[] | null, list: ModKeyList[] | undefined): Keyless[] {
  if (!mods || !list) return [];
  const listed = new Set(list.map((m) => m.modId));
  return mods.filter((m) => m.enabled && !listed.has(m.id)).map((m) => ({ modId: m.id, name: m.name, character: m.character }));
}

/** The ones a search is about: their name or their character has the words in it. */
export const keylessHits = (mods: Keyless[], words: string): Keyless[] =>
  words ? mods.filter((m) => low(m.name).includes(words) || low(m.character).includes(words)) : [];
