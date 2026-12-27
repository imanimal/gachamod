// Who the menu over the game lists (Overlay.tsx): the characters with their skins and other mods, who of them is on screen,
// and the order they were played in last. Owner: INGAME area.
import { useCallback, useEffect, useRef, useState } from "react";
import { errorText, library, type GameId, type LiveGroup, type LiveInfo, type ModEntry } from "../../lib/api";
import { t, tn } from "../../lib/i18n";
import { onApp } from "../../lib/store";
import { held } from "../../lib/tauri";
import { onPublish } from "../library/data";

/** Mods with no character sit under this name, last in the list. */
export const OTHER = t("Other mods");

const recentKey = (game: GameId) => `overlay.recent.${game}`;
export function recent(game: GameId): string[] {
  try { return (JSON.parse(localStorage.getItem(recentKey(game)) ?? "[]") as unknown[]).filter((x): x is string => typeof x === "string"); } catch { return []; }
}
export function touch(game: GameId, character: string) {
  try { localStorage.setItem(recentKey(game), JSON.stringify([character, ...recent(game).filter((c) => c !== character)].slice(0, 40))); } catch { /* the order just isn't kept */ }
}
/** The player has picked something in the menu before, in any game. */
export const pickedBefore = () => { try { return Object.keys(localStorage).some((k) => k.startsWith("overlay.recent.")); } catch { return true; } };

/** One character in the list: the skins that switch in game (if any) and the rest of its mods. `here`: on screen in
 *  the game when the menu opened, as far as the game says it in time (LiveInfo.onScreenSure). */
export interface Who { name: string; group: LiveGroup | null; mods: ModEntry[]; showing: string | null; here: boolean;
  /** The mods the player just asked for that aren't in yet (wishes.ts). */
  way?: ReadonlySet<string> }
export const NOBODY: Who = { name: "", group: null, mods: [], showing: null, here: false };
/** What the button that takes everything off a character is called among the controls (Wish.at). */
export const noneOf = (w: Who) => `none ${w.name}`;

/** Who the game says is on screen. `here`: the characters on screen, the one that came on screen last first. `lead`:
 *  the characters the list starts with: those, or with nobody on screen (a menu or a loading screen in the game) the
 *  character seen last. */
export interface Seen { here: string[]; lead: string[] }
export function onScreenNames(info: LiveInfo | null): Seen {
  if (!info?.running) return { here: [], lead: [] };
  const name = (n: number) => info.groups.find((g) => g.group === n)?.character;
  // the ones without a mod that switches in game come after the ones with skins to pick
  const here = [...(info.onScreen ?? []).map(name).filter((c): c is string => !!c), ...(info.others ?? [])];
  const last = info.lastSeen != null ? name(info.lastSeen) : undefined;
  return { here, lead: here.length ? here : last ? [last] : [] };
}

/** The game's installed mods (null while reading), read again each time the menu opens and when the library changes.
 *  The third value is why the last read failed, or null. */
export function useMods(game: GameId, opened: number): [ModEntry[] | null, () => Promise<void>, string | null] {
  const [mods, setMods] = useState<ModEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const live = useRef(true);
  // an answer that comes after a later question's is older than what shows
  const asks = useRef({ last: 0, shown: 0 });
  const load = useCallback(() => {
    const ask = asks.current, mine = ++ask.last;
    const counts = () => live.current && mine > ask.shown && !!(ask.shown = mine);
    return library.list(game).then((l) => { if (counts()) { setMods(l); setError(null); } })
      .catch((e) => { if (counts()) { setMods((m) => m ?? []); setError(errorText(e)); } });
  }, [game]);
  useEffect(() => {
    live.current = true;
    void load();
    const off = held(library.onChanged((p) => { if (p.game === game) void load(); }));
    // what this window changed itself (a conflict settled on Problems, an install turned on): the backend only tells of others
    let timer = 0;
    const soon = () => { window.clearTimeout(timer); timer = window.setTimeout(() => void load(), 60); };
    const offOwn = onPublish((g) => { if (g === game) soon(); }), offApp = onApp((e) => { if (e.type === "library-refresh" && e.game === game) soon(); });
    return () => { live.current = false; window.clearTimeout(timer); off(); offOwn(); offApp(); };
  }, [game, opened, load]);
  return [mods, load, error];
}

/** A character's tip in the list: its mods, the one showing and whether it's on screen. */
export function whoTip(w: Who): string {
  const n = (w.group?.mods.length ?? 0) + w.mods.length;
  const count = tn(n, "{n} mod", "{n} mods");
  const tip = w.showing ? t("{name}: {count}, {showing} is showing", { name: w.name, count, showing: w.showing }) : t("{name}: {count}", { name: w.name, count });
  return w.here ? t("{tip}. On screen in the game now", { tip }) : tip;
}
