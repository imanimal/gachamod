// All mods: every mod of the game in one grid, under the same header as the roster, Problems and Trash, so switching
// between them only swaps what is under it. The "Agents" filter beside the search picks any number of characters and
// types (UI, Tools and fixes ...) at once, to see and change their mods together; with none picked every mod shows.
// The picks, like the search, stay while Mods is open. Owner: LIBRARY area (docs/spec.md, "Library").
import { useLayoutEffect, useMemo, useRef, useState, type Dispatch, type ReactNode, type SetStateAction } from "react";
import type { GameState, ModEntry } from "../../lib/api";
import { charNoun, gameName } from "../../lib/games";
import { t, tn } from "../../lib/i18n";
import { useProgress } from "../../lib/progress";
import { go } from "../../lib/store";
import { Icon, type IconName } from "../../ui/Icon";
import { Button, Empty, PageHeader, SearchField, formatBytes } from "../../ui/kit";
import { WaitTip } from "../../ui/WaitTip";
import { Popover } from "../../ui/Popover";
import { Portrait } from "../../ui/Portrait";
import type { RosterChar } from "../characters/roster";
import { LIB_KINDS, type LibKind } from "./kinds";
import { ModGrid } from "./ModGrid";
import { charPick, typePick, useModsView, useVisible, type ModsView, type Pick } from "./modFilters";
import { ModTools, ModToolsEnd, NoMatch } from "./ModTools";
import { placeMatcher, searchNames } from "./charSearch";
import { ModsNotices } from "./ModsNotices";

const labelOrder = new Intl.Collator(undefined, { sensitivity: "base" });

export function AllMods({ game, roster, mods, setMods, loaded, failure, scanning, rescan, tabs, docked }: {
  game: GameState; roster: RosterChar[] | null;
  mods: ModEntry[]; setMods: Dispatch<SetStateAction<ModEntry[]>>; loaded: boolean;
  /** Why the mods can't be listed (no Mods folder ...), shown in place of them. */
  failure: ReactNode | null;
  scanning: boolean; rescan: (quiet?: boolean) => Promise<void>;
  /** The Mods page switch, first in the header. */
  tabs: ReactNode;
  /** Three panes: the grid scrolls by itself beside the details. */
  docked: boolean;
}) {
  const gid = game.id;
  const { visible, kinds } = useVisible(mods);
  const v = useModsView(gid, visible, kinds, "all");
  const icons = useMemo(() => new Map((roster ?? []).map((x) => [x.name.toLowerCase(), x.icon])), [roster]);
  const size = useMemo(() => v.own.reduce((n, m) => n + m.sizeBytes, 0), [v.own]);
  // only the empty list's Rescan button draws the fill, so a full grid doesn't redraw on every scan step
  const scanFill = useProgress(scanning && !visible.length && "library_scan");
  const sub = failure ? undefined : !loaded && !mods.length ? t("Reading the Mods folder")
    : tn(v.own.length, "{n} mod, {on} on, {size}", "{n} mods, {on} on, {size}", { on: v.counts.on, size: formatBytes(size) });

  const empty = !visible.length ? <>
    <Empty icon="mods" title={t("No mods yet")}
      actions={<>
        <Button variant="primary" icon="browse" onClick={() => go("browse")}>{t("Browse mods")}</Button>
        <Button icon="refresh" busy={scanning} progress={scanFill} onClick={() => void rescan()} title={scanning ? undefined : t("Reads the Mods folder again, for mods put there outside gachamod")}>{scanning ? t("Reading the Mods folder") : t("Rescan")}</Button>
      </>}>
      {t("Get mods from Browse, or drop a .zip, .7z, or .rar anywhere on this window. If {game}'s Mods folder already has mods, Rescan picks them up.", { game: gameName(game) })}
    </Empty>
    {scanning && <WaitTip />}
  </> : <NoMatch v={v} />;

  const content = failure ?? <>
    <ModsNotices game={gid} ready={loaded} />
    <ModGrid game={gid} mods={v.shown} all={mods} setMods={setMods} view={v.prefs.view} loading={!loaded && !mods.length} icons={icons} empty={empty} bar />
  </>;
  return (
    <>
      <PageHeader title={t("Mods")} icon="mods" sub={sub}
        end={<ModToolsEnd v={v} scanning={scanning} rescan={rescan} />}
        actions={<>
          {tabs}
          <ModTools v={v} placeholder={t("Search mods")} after={<PickFilter game={gid} roster={roster} visible={visible} kinds={kinds} v={v} />} />
        </>} />
      {docked ? <div className="lib-main" data-keep-scroll="mods">{content}</div> : content}
    </>
  );
}

/** One line in the filter: a type or a character, with how many mods it has. */
interface Entry { key: Pick; label: string; n: number; icon?: IconName; title?: string; portrait?: { icon: string | null } }

/** The Agents filter: a button that names what is picked, and a list to tick any number of types and characters. */
function PickFilter({ game, roster, visible, kinds, v }: {
  game: GameState["id"]; roster: RosterChar[] | null; visible: ModEntry[]; kinds: Map<string, LibKind>; v: ModsView;
}) {
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  const [find, setFind] = useState("");
  const list = useRef<HTMLDivElement>(null);
  const chip = useRef<HTMLButtonElement>(null);
  // the chip's width before a pick changed it, so it grows or shrinks to the new name instead of jumping
  const from = useRef<number | null>(null);
  const { picks, setPicks } = v;
  const change = (next: (now: Pick[]) => Pick[]) => {
    from.current = chip.current?.getBoundingClientRect().width ?? null;
    setPicks(next);
  };
  useLayoutEffect(() => {
    const el = chip.current, was = from.current;
    from.current = null;
    if (!el || was === null || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const now = el.getBoundingClientRect().width;
    if (Math.abs(now - was) < 1) return;
    el.animate([{ width: `${was}px` }, { width: `${now}px` }], { duration: 220, easing: "cubic-bezier(.2, 0, 0, 1)" });
  }, [picks]);
  const many = charNoun(game), noun = many.toLowerCase();

  // the types with mods, then every character with mods by name (the roster's spelling and picture)
  const entries = useMemo<Entry[]>(() => {
    const byKind = new Map<LibKind, number>();
    for (const k of kinds.values()) byKind.set(k, (byKind.get(k) ?? 0) + 1);
    const types = LIB_KINDS.map((k): Entry => ({ key: typePick(k.value), label: k.label, n: byKind.get(k.value) ?? 0, icon: k.icon, title: k.title }));
    const known = new Map((roster ?? []).map((c) => [c.name.toLowerCase(), c]));
    const chars = new Map<string, Entry>();
    for (const m of visible) {
      if (!m.character) continue;
      const key = charPick(m.character);
      const e = chars.get(key);
      if (e) { e.n += 1; continue; }
      const c = known.get(m.character.toLowerCase());
      chars.set(key, { key, label: c?.name ?? m.character, n: 1, portrait: { icon: c?.icon ?? null } });
    }
    // a pick whose mods are all gone stays in the list, so it can be taken off
    for (const p of picks) {
      if (!p.startsWith("char:") || chars.has(p)) continue;
      const c = known.get(p.slice(5));
      chars.set(p, { key: p, label: c?.name ?? p.slice(5), n: 0, portrait: { icon: c?.icon ?? null } });
    }
    return [...types.filter((e) => e.n > 0 || picks.includes(e.key)), ...[...chars.values()].sort((a, b) => labelOrder.compare(a.label, b.label))];
  }, [kinds, visible, roster, picks]);
  if (!entries.length) return null;

  const names = picks.map((p) => entries.find((e) => e.key === p)?.label ?? p.slice(p.indexOf(":") + 1));
  // the same search as a character's page's list: other names and groups count (charSearch.ts)
  const fits = placeMatcher(find);
  const listed = fits ? entries.filter((e) => fits(e.portrait ? searchNames(game, e.label) : [e.label, e.title ?? ""])) : entries;
  const toggle = (key: Pick) => change((now) => (now.includes(key) ? now.filter((p) => p !== key) : [...now, key]));
  const close = () => { setAnchor(null); setFind(""); };

  return (
    <>
      <button ref={chip} type="button" className={`chip pick-chip${picks.length ? " on" : ""}`} aria-haspopup="dialog" aria-expanded={!!anchor}
        title={picks.length
          ? t("Showing the mods of {names}. Click to change", { names: names.join(", ") })
          : t("Show only the mods of the {noun} and types you pick", { noun })}
        onClick={(e) => (anchor ? close() : setAnchor(e.currentTarget))}>
        <Icon name="characters" />
        {/* a new name fades in while the chip grows to it */}
        <span key={names[0] ?? ""} className="chip-t pick-t">{names[0] ?? many}</span>
        {names.length > 1 && <span key={names.length} className="chip-n pick-more">+{names.length - 1}</span>}
        <Icon name="down" />
      </button>
      {anchor && (
        <Popover anchor={anchor} onClose={close} label={t("Show the mods of")} width="19em" align="start" stay>
          <div className="pick">
            <SearchField value={find} onChange={setFind} placeholder={t("Search {noun}", { noun })}
              title={t("Arrow down goes into the list, Enter ticks the first one")}
              onDown={() => list.current?.querySelector<HTMLElement>(".menu-i")?.focus()}
              onEnter={() => { if (listed[0]) toggle(listed[0].key); }} />
            {/* always there, so the list below doesn't move down at the first pick */}
            <Button size="sm" variant="ghost" icon="x" className="pick-clear" disabled={!picks.length} onClick={() => change(() => [])}
              title={picks.length ? t("Take every pick off and show every mod") : t("Nothing picked: every mod shows")}>
              {t("Show every mod")}
            </Button>
            <div ref={list} className="menu pick-list" role="menu" aria-label={many}>
              {listed.map((e, i) => {
                const on = picks.includes(e.key);
                // a line where the types end
                const sep = i > 0 && !listed[i - 1]!.portrait && !!e.portrait;
                return [
                  sep && <hr key={`sep:${e.key}`} />,
                  <button key={e.key} type="button" role="menuitemcheckbox" aria-checked={on} className={`menu-i pick-i${on ? " on" : ""}`}
                    title={e.title ? `${e.label}: ${e.title}` : undefined} onClick={() => toggle(e.key)}>
                    <span className="pick-box" aria-hidden="true">{on && <Icon name="check" />}</span>
                    <span className="pick-img">{e.portrait ? <Portrait game={game} name={e.label} icon={e.portrait.icon} size="1.6rem" /> : <Icon name={e.icon!} />}</span>
                    <span className="menu-t">{e.label}</span>
                    <span className="pick-n">{e.n}</span>
                  </button>,
                ];
              })}
              {!listed.length && <p className="hint pick-none">{t("Nothing matches")}</p>}
            </div>
          </div>
        </Popover>
      )}
    </>
  );
}
