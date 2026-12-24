// Sub-mods: the picker that makes a mod a sub-mod of another (opened from the mod menu's "Make sub-mod of" and the
// drawer's sub-mod line through askLib), and the quiet "Looks like an add-on for X" line gachamod shows on a mod it
// thinks goes with another (library/nesting.rs). Saying Dismiss there stores the pair, so it is never asked again in
// any place, and the picker lists the suggestions first. Owner: LIBRARY area.
import { useEffect, useMemo, useRef, useState, useSyncExternalStore, type KeyboardEvent } from "react";
import { errorText, library, type GameId, type ModEntry, type ParentSuggestion } from "../../lib/api";
import { useAdult } from "../../lib/adult";
import { held } from "../../lib/tauri";
import { t, tx } from "../../lib/i18n";
import { stillBusy } from "../../lib/clickWait";
import { Badge, Button, Dialog, SearchField } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { toast } from "../../ui/toast";
import { openDetails, setParent } from "./actions";
import { onPublish } from "./data";
import { Preview, pictureOf } from "./Preview";
import "./submod.css";

// ── suggestions, kept per game until the library changes ──

const kept = new Map<GameId, Promise<ParentSuggestion[]>>();
const subs = new Set<() => void>();
let version = 0;
let watching = false;
function stale() { kept.clear(); version++; subs.forEach((f) => f()); }
function suggestionsFor(game: GameId): Promise<ParentSuggestion[]> {
  if (!watching) {
    watching = true;
    held(library.onChanged(stale));
    onPublish(stale);
  }
  let p = kept.get(game);
  if (!p) {
    p = library.suggestParents(game).catch(() => [] as ParentSuggestion[]);
    kept.set(game, p);
  }
  return p;
}

/** The game's sub-mod suggestions, loaded again after any library change. Null while loading. */
function useParentSuggestions(game: GameId): ParentSuggestion[] | null {
  const v = useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => version);
  const [list, setList] = useState<ParentSuggestion[] | null>(null);
  useEffect(() => {
    let alive = true;
    void suggestionsFor(game).then((l) => { if (alive) setList(l); });
    return () => { alive = false; };
  }, [game, v]);
  return list;
}

const reasonTip = (s: ParentSuggestion, parent: string) =>
  s.reason === "folder" ? t("It sits inside {mod}'s folder", { mod: parent })
  : s.reason === "name" ? t("The name is {mod}'s name with an add-on word", { mod: parent })
  : t("It only changes parts that {mod} changes too", { mod: parent });

async function dismiss(game: GameId, s: ParentSuggestion) {
  try { await library.dismissParent(game, s.modId, s.parentId); stale(); }
  catch (e) { toast(errorText(e), true); }
}

/** The drawer's line for a mod that looks like an add-on of another: Yes makes it a sub-mod, Dismiss never asks
 *  about that pair again. Nothing for a mod without a suggestion. `mods`: the game's mods as the drawer has them. */
export function ParentSuggestionLine({ game, mod, mods }: { game: GameId; mod: ModEntry; mods: ModEntry[] }) {
  const all = useParentSuggestions(game);
  const s = mod.parent ? undefined : all?.find((x) => x.modId === mod.id);
  const parent = s && mods.find((m) => m.id === s.parentId);
  const [busy, setBusy] = useState(false);
  if (!s || !parent) return null;
  const yes = async () => { setBusy(true); try { await setParent(game, mod, parent.id, mods); stale(); } finally { setBusy(false); } };
  return (
    <div className="mod-drawer-family submod-hint" title={reasonTip(s, parent.name)}>
      <Icon name="link" />
      <span>{tx("Looks like an add-on for {mod}. Make it a sub-mod?", {
        mod: <button type="button" className="link-btn" onClick={() => openDetails(parent)} title={t("Open {mod}", { mod: parent.name })}>{parent.name}</button>,
      })}</span>
      <span className="submod-hint-a">
        <Button size="sm" variant="secondary" busy={busy} onClick={() => void yes()}
          title={t("{mod} turns on and off with {parent}", { mod: mod.name, parent: parent.name })}>{t("Yes")}</Button>
        <Button size="sm" variant="ghost" disabled={busy} onClick={() => void dismiss(game, s)} title={t("Don't suggest this again")}>{t("Dismiss")}</Button>
      </span>
    </div>
  );
}

// ── the picker ──

const norm = (s: string) => s.toLowerCase().normalize("NFKD").replace(/[\u0300-\u036f]/g, "");

/** Pick the mod `mod` is an add-on for: the same character's mods first (gachamod's suggestion on top, marked), then
 *  other suggestions, then the rest. The search box has the focus; Down goes into the list, Enter picks the first
 *  match. `onClose` closes it, picked or not. */
export function SubmodPicker({ game, mod, onClose }: { game: GameId; mod: ModEntry; onClose: () => void }) {
  const [mods, setMods] = useState<ModEntry[] | null>(null);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const listRef = useRef<HTMLDivElement>(null);
  const suggestions = useParentSuggestions(game);
  const adult = useAdult();
  useEffect(() => {
    let alive = true;
    library.list(game).then((l) => { if (alive) setMods(l); }, (e) => { if (alive) { setMods([]); toast(errorText(e), true); } });
    return () => { alive = false; };
  }, [game]);

  const me = mods?.find((m) => m.id === mod.id) ?? mod;
  const hasKids = !!mods?.some((m) => m.parent === me.id);
  const suggested = useMemo(() => new Map((suggestions ?? []).filter((s) => s.modId === me.id).map((s) => [s.parentId, s])), [suggestions, me.id]);
  const ordered = useMemo(() => {
    if (!mods) return [];
    const ch = me.character?.toLowerCase();
    const same = (m: ModEntry) => !!ch && m.character?.toLowerCase() === ch;
    return mods.filter((m) => m.id !== me.id && !m.parent)
      .sort((a, b) => Number(same(b)) - Number(same(a)) || Number(suggested.has(b.id)) - Number(suggested.has(a.id))
        || Number(b.id === me.parent) - Number(a.id === me.parent) || Number(b.enabled) - Number(a.enabled) || a.name.localeCompare(b.name));
  }, [mods, me, suggested]);
  const shown = useMemo(() => {
    const words = norm(query).split(/\s+/).filter(Boolean);
    if (!words.length) return ordered;
    return ordered.filter((m) => {
      const hay = norm(`${m.name} ${m.character ?? ""} ${m.tags.join(" ")} ${m.source?.submitter ?? ""} ${m.folder}`);
      return words.every((w) => hay.includes(w));
    });
  }, [ordered, query]);

  const pick = async (parent: string) => {
    if (busy) { stillBusy(); return; }
    setBusy(true);
    const ok = await setParent(game, me, parent, mods ?? undefined);
    setBusy(false);
    if (ok) { stale(); onClose(); }
  };
  const rows = () => [...(listRef.current?.querySelectorAll<HTMLElement>(".submod-row:not(:disabled)") ?? [])];
  const onListKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const all = rows();
    const i = all.indexOf(document.activeElement as HTMLElement);
    if (i < 0) return;
    const go = (n: number) => { e.preventDefault(); all[n]?.focus(); };
    if (e.key === "ArrowDown") go(Math.min(all.length - 1, i + 1));
    else if (e.key === "ArrowUp") { if (i === 0) { e.preventDefault(); listRef.current?.closest(".dialog")?.querySelector<HTMLInputElement>("input[type=search]")?.focus(); } else go(i - 1); }
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(all.length - 1);
  };

  const parentName = me.parent ? mods?.find((m) => m.id === me.parent)?.name : undefined;
  return (
    <Dialog title={t("Make {mod} a sub-mod of", { mod: me.name })} icon="link" size="md" className="submod-dialog" onClose={onClose} footer={<>
      {me.parent && <Button variant="ghost" icon="link" disabled={busy} onClick={() => void pick("")}
        title={parentName ? t("Unlink it from {mod}", { mod: parentName }) : t("Make it a separate mod again")}>{t("Make it a separate mod")}</Button>}
      <span className="grow" />
      <Button variant="ghost" onClick={onClose}>{t("Cancel")}</Button>
    </>}>
      <p className="hint submod-intro">{t("Pick the mod it goes with, like the outfit a hair recolour is for. It turns on and off with that mod")}</p>
      {hasKids ? (
        <p className="note">{t("{mod} already has sub-mods, so it can't be a sub-mod", { mod: me.name })}</p>
      ) : <>
        <SearchField value={query} onChange={setQuery} autoFocus placeholder={t("Search mods")}
          onEnter={() => { const first = shown[0]; if (first && query.trim() && first.id !== me.parent) void pick(first.id); }} onDown={() => rows()[0]?.focus()} />
        <div ref={listRef} className="submod-list" role="listbox" aria-label={t("Mods")} onKeyDown={onListKey}>
          {!mods ? <p className="hint">{t("Loading mods")}</p>
            : !shown.length ? <p className="hint">{query ? t("No mod matches \"{query}\"", { query }) : t("No other mods to pick")}</p>
            : shown.map((m, n) => {
              const s = suggested.get(m.id);
              const first = n === 0 && !!query.trim();
              return (
                <button key={m.id} type="button" role="option" aria-selected={first} className={`submod-row${first ? " is-first" : ""}${m.id === me.parent ? " is-current" : ""}`}
                  disabled={busy || m.id === me.parent} title={s ? reasonTip(s, m.name) : m.name} onClick={() => void pick(m.id)}>
                  <Preview className="submod-img" {...pictureOf(m, adult)} icon="mods" />
                  <span className="submod-t">
                    <span className="submod-name">{m.name}</span>
                    <span className="submod-sub hint">{m.character ?? t("No character")}{" · "}{m.enabled ? t("On") : t("Off")}</span>
                  </span>
                  {s && <Badge tone="accent" icon="sparkle">{t("Suggested")}</Badge>}
                  {m.id === me.parent && <Badge tone="muted" icon="check">{t("Now")}</Badge>}
                  {first && <kbd className="submod-k">{t("Enter")}</kbd>}
                </button>
              );
            })}
        </div>
      </>}
    </Dialog>
  );
}
