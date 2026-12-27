// The Keys tab of the menu over the game (Overlay.tsx). On the left the toggles of one mod, to change with a click
// (OverlayToggles.tsx); on the right the mods that are on, side by side: the characters on screen under a heading of
// their own, then the ones played last, then the mods without keys. A mod that is on can't be missing: who is on screen
// only decides the order (keyParts.ts). A search finds characters, mods, keys and what they do, also in mods the player
// left out of the key list (Settings > In game > Key list in game). Owner: INGAME area.
import { useEffect, useMemo, useRef, useState } from "react";
import type { GameId, KeyList, KeyRow, ModEntry, ModKeyList } from "../../lib/api";
import { t, tn } from "../../lib/i18n";
import type { NsfwMode } from "../../lib/prefs";
import { pref } from "../../lib/prefs";
import { menuHandler, type MenuEntry } from "../../ui/ContextMenu";
import { Button, SearchField, Segmented, Waiting } from "../../ui/kit";
import { TilePic } from "./TilePic";
import { byCharacter, keyHits, OTHER_MODS } from "./KeyListParts";
import { descName, useDescKeys } from "./keyDesc";
import { keylessHits, keyParts, type Keyless } from "./keyParts";
import type { LookThrough } from "./lookThrough";
import { TogglePanel } from "./OverlayToggles";

/** Which mods the tab lists: the ones that are on, or every mod with keys. ("here" is what it was saved as when it
 *  listed only the characters on screen.) */
type Scope = "here" | "all";
const scopePref = pref<Scope>("overlay.keysScope", "here", (r) => (r === "all" || r === "here" ? r : undefined), (v) => v);

export function KeysTab({ game, list, error, order, onScreen, since, keyless, opened, look, query, onRetry, onMine, onSettings, onSay, viewOf, modOf, menuOf, onReset }: {
  game: GameId; list: KeyList | null; error: string | null;
  /** The mods that are on and have no keys. */
  keyless: Keyless[];
  /** Counts the times the menu opened. */
  opened: number; look: LookThrough;
  /** What the search starts with: a mod's name when its Toggles tag opened this tab. */
  query?: string;
  /** Characters in the order they were played last (the same order as My mods). */
  order: string[];
  /** The characters on screen now (none: nobody, or the game can't tell). */
  onScreen: string[];
  /** Set when `onScreen` is an older answer: when the game gave it (Unix ms). */
  since: number | null;
  onRetry: () => void; onMine: () => void; onSettings: () => void;
  /** Whether a mod's picture shows, blurs or is left out as a mod for adults. */
  viewOf: (modId: string, name: string) => NsfwMode;
  /** A line for the bottom of the menu, for a change that failed. */
  onSay: (text: string, bad?: boolean) => void;
  modOf: (id: string) => ModEntry | null;
  /** A mod's right-click menu. */
  menuOf: (id: string) => MenuEntry[];
  onReset: (m: ModKeyList) => void;
}) {
  const [q, setQ] = useState(query ?? "");
  const scope = scopePref.use();
  const root = useRef<HTMLDivElement>(null);
  const words = q.trim().toLowerCase();
  // every mod that is on, whoever is on screen. A search also finds the ones the player left out of the list
  const showing = useMemo(() => list?.mods.filter((m) => m.showing) ?? [], [list]);
  const listed = useMemo(() => showing.filter((m) => m.listed), [showing]);
  const hidden = showing.length - listed.length;
  // all mods: the ones that are off too
  const all = useMemo(() => list?.mods ?? [], [list]);
  const pool = scope === "all" ? all : words ? showing : listed;
  const desc = useDescKeys(pool, game);
  const named = (m: ModKeyList) => (r: KeyRow) => descName(r, desc.get(m.modId));
  /** The mods a search finds, with the rows it found them by (all of them for a name). */
  const find = (mods: ModKeyList[]) => mods.flatMap((m) => { const hits = keyHits(m, words, named(m)); return hits ? [{ ...m, hits }] : []; });
  // Who is on screen follows the game while the menu is open, but not under the pointer: the tiles would move away
  // from the click. The newest answer goes in once it leaves them.
  const [here, setHere] = useState(onScreen);
  const newest = useRef(onScreen);
  const over = useRef(false);
  const hereKey = onScreen.join("\n");
  const follow = () => { if (!over.current) setHere((was) => (was.join("\n") === newest.current.join("\n") ? was : newest.current)); };
  useEffect(() => { newest.current = onScreen; follow(); }, [hereKey]); // eslint-disable-line react-hooks/exhaustive-deps
  const parts = useMemo(() => {
    const p = keyParts(find(pool), here);
    const flat = (mods: typeof p.here, first: string[]) => byCharacter(mods, first).flatMap((g) => g.mods);
    return { here: flat(p.here, here), also: flat(p.also, order) };
  }, [pool, words, order, desc, here]); // eslint-disable-line react-hooks/exhaustive-deps
  /** Matches among the mods that are off, for a way to All mods. */
  const elsewhere = useMemo(() => (scope === "here" && words ? find(all).length - find(showing).length : 0), [scope, words, all, showing, desc]); // eslint-disable-line react-hooks/exhaustive-deps
  /** Mods that are on and have no keys, last: the ones that match a search, or all of them, the characters on screen first. */
  const bare = useMemo(() => {
    const p = keyParts(words ? keylessHits(keyless, words) : keyless.filter((m) => m.character), here);
    return [...p.here, ...p.also];
  }, [keyless, words, here]);
  const none = !parts.here.length && !parts.also.length;

  // the mod on the left: the player's pick while it's listed, else the first
  const [sel, setSel] = useState<string | null>(null);
  useEffect(() => setSel(null), [words]);
  // reopened: still on the mod it was left on, unless other characters are on screen by now
  const leftWith = useRef(hereKey);
  useEffect(() => { if (leftWith.current !== newest.current.join("\n")) setSel(null); leftWith.current = newest.current.join("\n"); }, [opened]);
  const shown = [...parts.here, ...parts.also];
  const mod = shown.find((m) => m.modId === sel) ?? shown[0] ?? null;

  // on the first toggle once the list is read, so arrows and the D-pad move from there
  const ready = !!list;
  const toFirst = () => (root.current?.querySelector<HTMLElement>(".ov-trows .ov-tdo :is(input, button):not(:disabled)") ?? root.current?.querySelector<HTMLElement>(".ov-trows .ke-chip"))?.focus({ preventScroll: true });
  useEffect(() => {
    if (!ready || query) return;
    const timer = window.setTimeout(() => { if (!root.current?.contains(document.activeElement)) toFirst(); }, 80);
    return () => window.clearTimeout(timer);
  }, [ready, opened]); // eslint-disable-line react-hooks/exhaustive-deps

  if (error && !list) {
    return (
      <div className="ov-page ov-scroll">
        <div className="ov-empty bad">
          <p>{error}</p>
          <Button size="sm" icon="refresh" onClick={onRetry} title={t("Read the mods' keys again")}>{t("Try again")}</Button>
        </div>
      </div>
    );
  }
  if (!list) return <div className="ov-wait"><Waiting what={t("Reading mod keys")} /></div>;

  const empty = !list.settings.on ? (
    <div className="ov-empty"><p>{t("The key list is turned off for this game.")}</p>
      <Button size="sm" icon="settings" onClick={onSettings} title={t("Opens Settings › In game in the main gachamod window")}>{t("Key list settings")}</Button></div>
  ) : !list.mods.length ? (
    <p className="muted ov-empty">{t("No keys yet. Some mods have keys that change a part of them, like a jacket.")}</p>
  ) : null;
  if (empty) return <div className="ov-page ov-scroll">{empty}</div>;

  const tile = (m: ModKeyList & { hits: KeyRow[] }) => {
    const found = words && m.hits.length < m.rows.length ? m.hits.map((r) => `${named(m)(r) ?? r.what} (${r.keys[0]})`).join(", ") : null;
    return (
      <button key={m.modId} type="button" className={`ov-kt${m.modId === mod?.modId ? " on" : ""}`} aria-pressed={m.modId === mod?.modId} onClick={() => setSel(m.modId)} onContextMenu={menuHandler(() => menuOf(m.modId))}
        title={[m.character, m.name].filter(Boolean).join(": ")}>
        <span className={`ov-kpic${viewOf(m.modId, m.name) === "blur" ? " blur" : ""}`}><TilePic view={viewOf(m.modId, m.name)} preview={m.preview} thumb={m.thumb} /></span>
        <span className="ov-kmod-t">
          <span className="ov-kmod-n">{m.character ?? OTHER_MODS}</span>
          <span className="ov-kt-m">{m.name}</span>
          <span className="ov-kmod-s">{found ?? [!m.showing ? t("Off") : null, tn(m.rows.length, "{n} toggle", "{n} toggles")].filter(Boolean).join(", ")}</span>
        </span>
      </button>
    );
  };
  return (
    <div className="ov-page ov-keys" ref={root}>
      <section className="ov-ktog ov-keep ov-scroll">
        {mod ? <TogglePanel key={mod.modId} game={game} m={mod} desc={desc.get(mod.modId)} opened={opened} view={viewOf(mod.modId, mod.name)} look={look} onSay={onSay} menu={() => menuOf(mod.modId)} onReset={() => onReset(mod)} />
          : <div className="ov-empty"><p className="muted">{none && !words && scope === "here" && hidden ? t("You left the mods showing now out of the list.") : words ? t("Nothing to change here.") : t("None of the mods showing now has keys. Turn one on in My mods.")}</p>
            {!words && <Button size="sm" icon="mods" onClick={onMine} title={t("Your characters and their mods (Tab switches)")}>{t("My mods")}</Button>}</div>}
      </section>
      <section className="ov-klist ov-scroll" onPointerEnter={() => { over.current = true; }} onPointerLeave={() => { over.current = false; follow(); }}>
        <div className="ov-kbar">
          <SearchField value={q} onChange={setQ} placeholder={t("Search")} title={t("Find a character, mod, key, or what a key does")} onEnter={() => window.setTimeout(toFirst, 0)} />
          <Segmented<Scope> size="sm" label={t("Which mods")} value={scope} onChange={(v) => void scopePref.set(v)} options={[
            { value: "here", label: t("Mods on"), title: t("Every mod that is on, with the characters on screen first") },
            { value: "all", label: t("All mods"), title: t("Every mod with keys, also the ones that are off") },
          ]} />
        </div>
        {elsewhere > 0 ? (
          <p className="muted ov-khidden">
            {none && !bare.length ? t("Only mods that are off match.") : tn(elsewhere, "{n} mod that is off matches too.", "{n} mods that are off match too.")}
            <Button size="sm" variant="ghost" onClick={() => void scopePref.set("all")} title={t("Search the mods that are off too")}>{t("All mods")}</Button>
          </p>
        ) : none && words && !bare.length ? <p className="muted ov-none">{t("No character, mod, or key matches that.")}</p> : null}
        {parts.here.length > 0 && <><h2 className="ov-kpart">{since ? t("On screen at {time}", { time: new Date(since).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }) }) : t("On screen")}</h2><div className="ov-kgrid">{parts.here.map(tile)}</div></>}
        {parts.also.length > 0 && <>{parts.here.length > 0 && <h2 className="ov-kpart">{scope === "all" ? t("Other mods") : t("Also on")}</h2>}<div className="ov-kgrid">{parts.also.map(tile)}</div></>}
        {bare.length > 0 && (
          <>
            <h2 className="ov-kpart">{t("On, without keys")}</h2>
            <div className="ov-kgrid">
              {bare.map((k) => {
                const m = modOf(k.modId);
                return (
                  <div key={k.modId} className="ov-kt bare" onContextMenu={menuHandler(() => menuOf(k.modId))} title={t("{name} is on and has no keys.", { name: k.name })}>
                    <span className={`ov-kpic${viewOf(k.modId, k.name) === "blur" ? " blur" : ""}`}><TilePic view={viewOf(k.modId, k.name)} preview={m?.preview} thumb={m?.thumb} /></span>
                    <span className="ov-kmod-t"><span className="ov-kmod-n">{k.character ?? OTHER_MODS}</span><span className="ov-kt-m">{k.name}</span></span>
                  </div>
                );
              })}
            </div>
          </>
        )}
        {hidden > 0 && !words && scope === "here" && (
          <p className="muted ov-khidden">
            {tn(hidden, "{n} mod showing now isn't listed: you left it out.", "{n} mods showing now aren't listed: you left them out.")}
            <Button size="sm" variant="ghost" onClick={onSettings} title={t("Choose which mods the key list shows. Opens Settings › In game in the main gachamod window")}>{t("Choose mods")}</Button>
          </p>
        )}
      </section>
    </div>
  );
}
