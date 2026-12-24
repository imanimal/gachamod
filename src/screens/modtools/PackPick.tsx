// The list of mods in the share and import windows: a search, filters with counts, a heading with a box for each
// character, and picking like in the library. A click flips a row, Shift+click gives every row from the last clicked one
// the same state, Ctrl+click flips one and leaves the last clicked row where it was. Up and Down move, Space flips,
// Shift+Up and Down take the rows between along, Ctrl+A picks all shown. Rows are drawn in batches. Owner: MODTOOLS area.
import { memo, useDeferredValue, useEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import { gameName } from "../../lib/games";
import { useGames } from "../../lib/store";
import { t } from "../../lib/i18n";
import { Icon } from "../../ui/Icon";
import { LazyImg } from "../../ui/LazyImg";
import { Button, Chip, SearchField, formatBytes } from "../../ui/kit";
import { between, useSelectAllKey } from "../../ui/selectAll";
import { useBatched } from "../library/useBatched";
import { clicked, found, inverted, itemsOf, put, type PickMod } from "./picking";

export interface PackMod extends PickMod { size: number; gbModId: number | null; src: string | null; tags: ReactNode }
/** `has`: the mods it shows. One that would show all of them, or none, isn't offered. */
export interface PackFilter { id: string; label: string; has: (m: PackMod) => boolean }

export function PackPick({ label, mods, filters, picked, onPick, disabled }:
  { label: string; mods: PackMod[]; filters: PackFilter[]; picked: ReadonlySet<string>; onPick: (next: Set<string>) => void; disabled: boolean }) {
  const games = useGames();
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState("");
  const typed = useDeferredValue(query);
  const offered = useMemo(() => filters.map((f) => ({ ...f, n: mods.filter(f.has).length })).filter((f) => f.n > 0 && f.n < mods.length), [filters, mods]);
  const by = offered.find((f) => f.id === filter);
  const items = useMemo(() => itemsOf(found(by ? mods.filter(by.has) : mods, typed)), [mods, by?.id, typed]); // eslint-disable-line react-hooks/exhaustive-deps
  const shown = useMemo(() => items.flatMap((i) => (i.kind === "mod" && i.mod.usable ? [i.mod.key] : [])), [items]);
  // what the arrows stop at
  const stops = useMemo(() => items.flatMap((i, at) => (i.kind === "char" ? i.keys.length > 0 : i.kind === "mod" && i.mod.usable) ? [{ id: i.id, at }] : []), [items]);
  const total = useMemo(() => mods.filter((m) => m.usable).length, [mods]);

  const list = useRef<HTMLUListElement>(null);
  const last = useRef<string | null>(null);
  /** Shift+Up and Down so far: where it began, what was picked then. */
  const run = useRef<{ from: string; base: ReadonlySet<string> } | null>(null);
  const [focus, setFocus] = useState<string | null>(null);
  const { limit, more, sentinel, reveal } = useBatched(items.length, `${by?.id ?? ""} ${typed}`);
  useEffect(() => { list.current?.scrollTo({ top: 0 }); }, [by?.id, typed]);
  useSelectAllKey(list, disabled || !shown.length ? null : () => { run.current = null; onPick(put(picked, shown, true)); });

  const pickAll = (next: Set<string>) => { run.current = null; onPick(next); };
  const flip = (id: string, shift: boolean, ctrl: boolean) => {
    const group = items.find((i) => i.id === id);
    if (disabled || !group || group.kind === "game") return;
    run.current = null;
    if (group.kind === "char") { onPick(put(picked, group.keys, !group.keys.every((k) => picked.has(k)))); return; }
    if (!group.mod.usable) return;
    onPick(clicked(picked, shown, id, last.current, shift));
    if (!ctrl) last.current = id;
  };
  const onClick = (e: MouseEvent) => {
    const row = (e.target as Element).closest<HTMLElement>("[data-k]");
    if (!row) return;
    const button = row.querySelector<HTMLElement>("button");
    if (button && document.activeElement !== button) button.focus({ preventScroll: true });
    flip(row.dataset.k!, e.shiftKey, e.ctrlKey || e.metaKey);
  };
  const go = (id: string, at: number) => {
    const land = () => list.current?.querySelector<HTMLElement>(`[data-k="${CSS.escape(id)}"] button`)?.focus();
    setFocus(id);
    if (at < limit) land(); else { reveal(at, 30); requestAnimationFrame(land); }
  };
  const onKey = (e: KeyboardEvent) => {
    const id = (e.target as Element).closest<HTMLElement>("[data-k]")?.dataset.k;
    if (!id || e.altKey) return;
    if (e.key === " ") { e.preventDefault(); if (!e.repeat) flip(id, e.shiftKey, e.ctrlKey || e.metaKey); return; }
    const here = stops.findIndex((s) => s.id === id);
    const to = e.key === "ArrowDown" ? here + 1 : e.key === "ArrowUp" ? here - 1 : e.key === "Home" ? 0 : e.key === "End" ? stops.length - 1 : null;
    const next = to === null ? undefined : stops[Math.max(0, Math.min(stops.length - 1, to))];
    if (!next) return;
    e.preventDefault();
    go(next.id, next.at);
    if (!e.shiftKey) { run.current = null; return; }
    if (disabled) return;
    // from the row the keys were on: the ones between get the state that row has, and one the run leaves again goes back
    const usable = new Set(shown);
    if (!run.current) { if (!usable.has(id)) return; run.current = { from: id, base: picked }; last.current = id; }
    const { from, base } = run.current;
    onPick(put(base, between(stops.map((s) => s.id), from, next.id).filter((k) => usable.has(k)), base.has(from)));
  };

  const tab = stops.some((s) => s.id === focus) ? focus : stops[0]?.id;
  return (
    <div className="pack-pick">
      {mods.length > 1 && (
        <div className="pack-find row">
          <SearchField value={query} onChange={setQuery} placeholder={t("Search mods or characters")} onDown={() => { if (stops[0]) go(stops[0].id, stops[0].at); }} />
          {offered.length > 0 && <Chip on={!by} count={mods.length} onClick={() => setFilter("")}>{t("All")}</Chip>}
          {offered.map((f) => <Chip key={f.id} on={by?.id === f.id} count={f.n} onClick={() => setFilter(by?.id === f.id ? "" : f.id)}>{f.label}</Chip>)}
        </div>
      )}
      <ul ref={list} className={`pack-mods${mods.length > 6 ? " is-long" : ""}`} aria-label={label} onClick={onClick} onKeyDown={onKey} onFocus={(e) => setFocus(e.target.closest<HTMLElement>("[data-k]")?.dataset.k ?? null)}
        onKeyUp={(e) => { if (e.key === " ") e.preventDefault(); }}>
        {(more ? items.slice(0, limit) : items).map((i) => i.kind === "game"
          ? <li key={i.id} className="pack-game field-l">{gameName(games.find((g) => g.id === i.game)) || i.game}</li>
          : i.kind === "char"
            ? <PackHead key={i.id} id={i.id} name={i.name} n={i.keys.reduce((n, k) => n + (picked.has(k) ? 1 : 0), 0)} of={i.keys.length} tab={tab === i.id} disabled={disabled} />
            : <PackRow key={i.id} m={i.mod} on={picked.has(i.id)} tab={tab === i.id} disabled={disabled || !i.mod.usable} />)}
        {more && <li ref={sentinel} style={{ height: 1 }} aria-hidden="true" />}
        {!items.length && <li className="hint pack-none">{t("Nothing matches")}</li>}
      </ul>
      <div className="pack-count row">
        <span className="pack-n" role="status" title={t("Shift+click picks or unpicks every mod since the last one you clicked. Ctrl+A picks all shown")}>{t("{n} of {total} picked", { n: picked.size, total })}</span>
        {total > 1 && (
          <>
            <Button size="sm" variant="ghost" disabled={disabled || !shown.length} onClick={() => pickAll(put(picked, shown, true))}>{t("Select all")}</Button>
            <Button size="sm" variant="ghost" disabled={disabled || !shown.length} onClick={() => pickAll(put(picked, shown, false))}>{t("Select none")}</Button>
            <Button size="sm" variant="ghost" disabled={disabled || !shown.length} onClick={() => pickAll(inverted(picked, shown))}>{t("Invert")}</Button>
          </>
        )}
      </div>
    </div>
  );
}

const PackHead = memo(function PackHead({ id, name, n, of, tab, disabled }: { id: string; name: string | null; n: number; of: number; tab: boolean; disabled: boolean }) {
  return (
    <li className="pack-char" data-k={id}>
      <button type="button" role="checkbox" aria-checked={of > 0 && n === of ? true : n ? "mixed" : false} className={`check${n ? " on" : ""}${of ? "" : " off"}`} disabled={disabled || !of} tabIndex={tab ? 0 : -1}>
        <span className="check-box" aria-hidden="true"><Icon name={n && n < of ? "minus" : "check"} /></span>
        <span className="check-t field-l">{name ?? t("No character")}</span>
        {of > 1 && <span className="hint">{n}/{of}</span>}
      </button>
    </li>
  );
});

const PackRow = memo(function PackRow({ m, on, tab, disabled }: { m: PackMod; on: boolean; tab: boolean; disabled: boolean }) {
  const [broken, setBroken] = useState(false);
  return (
    <li className={`pack-mod${on ? " on" : ""}`} data-k={m.key} title={m.gbModId ? `https://gamebanana.com/mods/${m.gbModId}` : undefined}>
      <button type="button" role="checkbox" aria-checked={on} className={`check${on ? " on" : ""}${disabled ? " off" : ""}`} disabled={disabled} tabIndex={tab ? 0 : -1}>
        <span className="check-box" aria-hidden="true"><Icon name="check" /></span>
        <span className="check-t pack-mod-main">
          <span className="pack-mod-img" aria-hidden="true">
            {m.src && !broken ? <LazyImg src={m.src} alt="" decoding="async" onError={() => setBroken(true)} /> : <Icon name="package" />}
          </span>
          <span className="pack-mod-t">
            <span className="pack-mod-name">{m.name}</span>
            {m.size > 0 && <span className="pack-mod-sub hint">{formatBytes(m.size)}</span>}
          </span>
        </span>
      </button>
      <span className="pack-mod-tags">{m.tags}</span>
    </li>
  );
});
