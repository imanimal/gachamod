// Turning one mod on while its character already has another mod on: the backend turns the other off only when the
// two clash (they change the same parts; library.rs `clashes`), so a hair recolour or a bottom stays on next to an
// outfit and a sub-mod never turns anything off. Nothing asks: a swap happens at once and the card that went off
// offers Keep both for a few seconds (actions.ts, keepBothOffer). The "<game>.oneSkin" setting "0" keeps both on
// every time; anything else swaps. Shift+click on a switch keeps both on for that one switch. Owner: LIBRARY area.
import { library, settings, type GameId, type ModEntry } from "../../lib/api";
import { liveCharacterOf } from "../ingame/data";

/** The answer for a switch. `turnOffOthers` goes to library.setEnabled; `parent` makes the mod a sub-mod of that one
 *  (no longer offered here, read by the profile page). */
export interface OnChoice { turnOffOthers?: boolean; parent?: string }

const same = (a?: string | null, b?: string | null) => !!a && !!b && a.toLowerCase() === b.toLowerCase();
const rootOf = (m: ModEntry) => m.parent || m.id;

/** The other mods that are on for the same character and aren't part of `mod`'s family (its parent, its sub-mods,
 *  the parent's other sub-mods). A sub-mod whose parent is on turns nothing off, so it has none; one whose parent is
 *  off brings the parent on too, so the parent's character counts. */
export function overlapping(mod: ModEntry, all: ModEntry[]): ModEntry[] {
  const parent = mod.parent ? all.find((m) => m.id === mod.parent) : undefined;
  if (parent?.enabled) return [];
  const who = mod.character ?? parent?.character;
  if (!who) return [];
  const root = rootOf(mod);
  return all.filter((o) => o.enabled && o.id !== mod.id && rootOf(o) !== root && same(o.character, who));
}

const shown = (el: Element) => el.isConnected && el.getClientRects().length > 0 && el.getBoundingClientRect().width > 0;
const shownOne = (sel: string) => [...document.querySelectorAll(sel)].find(shown) ?? null;

/** A mod's card on screen: the switch that was just used, or the card's footer (other screens keep hidden copies of
 *  cards). */
export function anchorFor(modId: string): Element | null {
  const sel = `[data-mod="${CSS.escape(modId)}"]`;
  const active = document.activeElement;
  if (active && active.closest(sel) && shown(active)) return active;
  return shownOne(`${sel} .mod-card-foot`) ?? shownOne(sel);
}

/** The mods on for the same characters as `going` that aren't part of their families, for turning several on at once. */
export function overlappingAll(going: ModEntry[], all: ModEntry[]): ModEntry[] {
  const roots = new Set(going.map(rootOf));
  const seen = new Set<string>();
  return going.flatMap((m) => overlapping(m, all)).filter((o) => !roots.has(rootOf(o)) && !seen.has(o.id) && !!seen.add(o.id));
}

/** Whether turning mods on turns the character's clashing mods off: {} when none clash, else the game's setting
 *  ("0" keeps both, anything else swaps). Live skins switch, so they never count. Never null: nothing asks any more,
 *  `_at` stays for the callers that pass where a question used to show. */
export async function askOverlap(game: GameId, mods: ModEntry | ModEntry[], all: ModEntry[], _at?: Element | null): Promise<OnChoice | null> {
  const going = (Array.isArray(mods) ? mods : [mods]).filter((m) => !liveCharacterOf(game, m.id));
  if (!going.length) return {};
  const near = overlappingAll(going, all).filter((o) => !liveCharacterOf(game, o.id));
  if (!near.length) return {};
  // of the character's other mods, only the ones that change the same parts count
  const clash = await library.overlapping(game, going.map((m) => m.id), near.map((m) => m.id)).catch(() => near.map((m) => m.id));
  if (!near.some((o) => clash.includes(o.id))) return {};
  const rule = await settings.get(`${game}.oneSkin`).catch(() => null);
  return { turnOffOthers: rule !== "0" };
}
