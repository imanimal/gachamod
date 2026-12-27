// The mods of one character in the menu over the game (Overlay.tsx, My mods): tiles with the name on the picture, as
// big as they can be with all of them in view, so three skins get large pictures and twenty still show at once.
// Owner: INGAME area.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type RefObject } from "react";
import type { ModEntry } from "../../lib/api";
import { stops, t } from "../../lib/i18n";
import { modOutfit } from "../../lib/outfits";
import type { NsfwMode } from "../../lib/prefs";
import { useProgress } from "../../lib/progress";
import { menuHandler, type MenuEntry } from "../../ui/ContextMenu";
import { Icon } from "../../ui/Icon";
import { IconButton } from "../../ui/kit";
import { drawRing, type Ring } from "../../ui/ring";
import type { Mark } from "../fixes/marks";
import { TilePic } from "./TilePic";
import { RING_MS } from "./wishes";

/** In rem: the space between tiles, how narrow and how wide one gets, and what else stands in the pane. */
const GAP = .6, MIN = 8, MAX = 17, REST = 5;

/** How many of `n` tiles go beside each other in `w` by `h` pixels: as few as show all of them without scrolling, and
 *  with too many for that as many as stay readable. */
export function columnsFor(w: number, h: number, n: number, rem = 16): number {
  const most = Math.max(1, Math.floor((w / rem + GAP) / (MIN + GAP)));
  let best = 0, size = 0;
  for (let c = 1; c <= most; c++) {
    const wide = Math.min(MAX, (w / rem - GAP * (c - 1)) / c);
    if (Math.ceil(n / c) * (wide * .75 + GAP) <= h / rem && wide >= size) { best = c; size = wide; }
  }
  return best || most;
}

/** The columns for the pane `ref` is on. `at`: changes when that is another element. */
export function useFit<T extends HTMLElement>(n: number, at: string): [RefObject<T | null>, CSSProperties] {
  const ref = useRef<T>(null);
  const [cols, setCols] = useState(4);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const fit = () => {
      const rem = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
      const s = getComputedStyle(el);
      setCols(columnsFor(el.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight), el.clientHeight - REST * rem, n, rem));
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(el);
    return () => ro.disconnect();
  }, [n, at]);
  return [ref, { "--cols": cols } as CSSProperties];
}

/** The ring on the control that was pressed, while what it asked for isn't there yet. It takes the next press like any other.
 *  `which`: `control` is another one when this changes. It fills while a running game loads the change (lib/gameSwitch.ts). */
export function useWishRing(control: () => HTMLElement | null | undefined, on: boolean, which?: unknown) {
  const ring = useRef<Ring | null>(null), part = useProgress(on && "switcher_shown"), far = useRef(part);
  far.current = part;
  useEffect(() => {
    if (!on) return;
    const timer = window.setTimeout(() => { const el = control(); if (el) { ring.current = drawRing(el, null, null); ring.current.free(true); if (far.current !== null) ring.current.progress(far.current); } }, RING_MS);
    return () => { window.clearTimeout(timer); ring.current?.end(false); ring.current = null; };
  }, [on, which]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { ring.current?.progress(part); }, [part]);
}

export function tileOutfit(m: ModEntry | null | undefined) {
  const o = m ? modOutfit(m) : null;
  return o && m?.character ? { character: m.character, name: o.name } : null;
}

/** "way": wanted, and the game doesn't show it yet. "wait": it comes with the game's next reload. */
export type TileState = "off" | "way" | "wait" | "on";

/** The character without mods: a small button by the name. */
export function NoneTile({ state, ring, title, onPick }: { state: TileState; ring: boolean; title: string; onPick: () => void }) {
  const tile = useRef<HTMLButtonElement>(null), on = state === "on";
  useWishRing(() => tile.current, ring);
  return (
    <button ref={tile} type="button" aria-pressed={on} className={`ov-tile ov-off${on ? " on" : state === "off" ? "" : " way"}`} title={title} onClick={() => { if (state === "off") onPick(); }}>
      <Icon name={on ? "check" : "block"} />{t("No skin")}
    </button>
  );
}

/** The word on a tile's picture. That it needs a reload says more than that it is new. */
export const tileMark = ({ fresh, still, wait, broken, notIn, coming }: { fresh?: boolean; still?: boolean; wait?: boolean; broken?: boolean; notIn?: boolean; coming?: boolean }): string | null =>
  broken ? t("Broken") : notIn ? t("Not in game") : coming ? t("Loading") : wait ? t("Next reload") : fresh ? t("New") : still ? t("Still in game") : null;

/** `onPick` gets whether Shift was held. `menu`: its right-click menu. `fresh`: a skin not shown in game yet, marked
 *  New; `onHint` hears when it has the pointer or the focus, so the menu can say what to do if it looks wrong. */
export function Tile({ i, state, ring, check, name, preview, thumb, icon = "mods", view, fresh, still, wait, trouble, notIn, coming, shift, title, onPick, onMore, onHint, menu, outfit }: {
  i: number; state: TileState; check?: boolean;
  /** The last thing the player asked for, and not there yet. */
  ring?: boolean;
  /** Off here, and the game still draws it until it reloads. */
  still?: boolean;
  /** The game gets it at its next reload: picked and not in yet, or a skin it hasn't read. */
  wait?: boolean;
  /** What is wrong with it (fixes/marks.ts): said on the tile, in words. */
  trouble?: Mark | null;
  /** On, but the running game didn't take it (api `SwitcherStatus.out`). */
  notIn?: boolean;
  /** On, and the running game is still loading it. */
  coming?: boolean;
  /** Shift+Enter does something different here (turns it on next to the others). */
  shift?: boolean; name: string;
  /** The mod's preview and its small copy (ModEntry.thumb), shown when there is one. */
  preview?: string | null; thumb?: string | null; icon?: "mods" | "block"; view?: NsfwMode; fresh?: boolean; title: string;
  /** The official outfit the mod needs (lib/outfits.ts), after its name. */
  outfit?: { character: string; name: string } | null;
  onPick: (shift: boolean) => void; onMore?: () => void; onHint?: (on: boolean) => void; menu?: () => MenuEntry[];
}) {
  const bad = trouble?.tone === "bad", mark = tileMark({ fresh, still, wait, broken: bad, notIn, coming }), on = state === "on";
  const tile = useRef<HTMLButtonElement>(null);
  useWishRing(() => tile.current, !!ring);
  return (
    <div className="ov-cell" style={{ "--i": Math.min(i, 16) } as CSSProperties} onContextMenu={menu ? menuHandler(menu) : undefined}>
      <button ref={tile} type="button" role={check ? "checkbox" : "radio"} aria-checked={on} data-shift={shift || undefined} className={`ov-tile${on ? " on" : state === "off" ? "" : " way"}`}
        // a double-click is one click, and a key held down one press
        onClick={(e) => { if (e.detail < 2) onPick(e.shiftKey); }} title={trouble ? stops([trouble.line, title]) : title}
        onFocus={() => onHint?.(true)} onBlur={() => onHint?.(false)} onMouseEnter={() => onHint?.(true)} onMouseLeave={() => onHint?.(false)}
        onKeyDown={(e) => { if (e.key !== "Enter" || !(e.shiftKey || e.repeat)) return; e.preventDefault(); if (!e.repeat) onPick(true); }}>
        <span className={`ov-pic${view === "blur" ? " blur" : ""}`}><TilePic view={view} preview={preview} thumb={thumb} icon={icon} /></span>
        {(mark || trouble) && <span className="ov-marks">
          {mark && <span className={`ov-new${bad ? " is-bad" : ""}`}>{bad && <Icon name="warn" />}{mark}</span>}
          {trouble && !bad && <span className="ov-new is-warn"><Icon name="warn" />{trouble.word}</span>}
        </span>}
        <span className="ov-label"><span className="ov-t">{name}{outfit && <span className="ov-outfit"
          title={t("Made for {name}'s {outfit} outfit, so it only shows while {name} wears that outfit in game", { name: outfit.character, outfit: outfit.name })}> · {outfit.name}</span>}{trouble && !trouble.quiet && <span className="ov-why">{trouble.line}</span>}</span>{on && <span className="ov-check"><Icon name="check" /></span>}</span>
      </button>
      {onMore && <IconButton size="sm" icon="info" label={t("Details of {name}", { name })} title={t("Details (I)")} className="ov-more" onClick={onMore} />}
    </div>
  );
}
