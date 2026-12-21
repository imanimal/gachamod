// The Keys tab of the menu over the game (Overlay.tsx): the toggle keys of the mods showing now, grouped by
// character (the ones played last first), with a search by character, mod or key. A click on a key rebinds it in the
// mod's ini, with Undo (keys.rs through ui/KeyEditor.tsx). Mods the player left out aren't listed (Settings > In game
// > Key list in game). Owner: INGAME area.
import { useEffect, useMemo, useRef, useState } from "react";
import { errorText, modKeys, type GameId, type KeyLine, type KeyList, type KeyRow, type ModKeyList } from "../../lib/api";
import { t, tn } from "../../lib/i18n";
import type { DescKey } from "../../lib/keybinds";
import { pref } from "../../lib/prefs";
import { Icon } from "../../ui/Icon";
import { KeyChip, recordEdit } from "../../ui/KeyEditor";
import { Button, SearchField, Segmented, Waiting } from "../../ui/kit";
import { TilePic } from "./TilePic";
import { Portrait } from "../../ui/Portrait";
import { byCharacter, keyHits, rowNote, rowTip } from "./KeyListParts";
import { descName, useDescKeys } from "./keyDesc";
import "../../ui/key-editor.css";

/** Which mods the tab lists: the ones of the characters on screen, or every mod that is on. */
type Scope = "here" | "all";
const scopePref = pref<Scope>("overlay.keysScope", "here", (r) => (r === "all" || r === "here" ? r : undefined), (v) => v);

export function KeysTab({ game, list, error, order, onScreen, query, onRetry, onMine, onSettings, onSay, blurOf }: {
  game: GameId; list: KeyList | null; error: string | null;
  /** What the search starts with: a mod's name when its Toggles tag opened this tab. */
  query?: string;
  /** Characters in the order they were played last (the same order as My mods). */
  order: string[];
  /** The characters on screen now, or the one seen last (none: the game can't tell). */
  onScreen: string[];
  onRetry: () => void; onMine: () => void; onSettings: () => void;
  /** Whether a mod's picture blurs as a mod for adults. */
  blurOf: (modId: string, name: string) => boolean;
  /** A line for the bottom of the menu, for a rebind that failed. */
  onSay: (text: string, bad?: boolean) => void;
}) {
  const [q, setQ] = useState(query ?? "");
  const scope = scopePref.use();
  const root = useRef<HTMLDivElement>(null);
  const words = q.trim().toLowerCase();
  // on screen: the skins showing of the characters the game sees, and mods with no character (always on). With
  // nobody seen (a menu or a loading screen) every skin showing
  const here = useMemo(() => new Set(onScreen), [onScreen]);
  const showing = useMemo(() => list?.mods.filter((m) => m.showing && (!here.size || !m.character || here.has(m.character))) ?? [], [list, here]);
  const listed = useMemo(() => showing.filter((m) => m.listed), [showing]);
  const hidden = showing.length - listed.length;
  // all mods: every mod that is on, standby skins and mods left out of the key list too
  const all = useMemo(() => list?.mods ?? [], [list]);
  const pool = scope === "all" ? all : listed;
  const desc = useDescKeys(pool);
  const named = (m: ModKeyList) => (r: KeyRow) => descName(r, desc.get(m.modId));
  const find = (mods: ModKeyList[]) => mods.flatMap((m) => { const rows = keyHits(m, words, named(m)); return rows ? [{ ...m, rows }] : []; });
  const groups = useMemo(() => byCharacter(find(pool), order), [pool, words, order, desc]); // eslint-disable-line react-hooks/exhaustive-deps
  /** Matches the other scope has that this one doesn't, for a way there. */
  const elsewhere = useMemo(() => (scope === "here" && words ? find(all).length - find(listed).length : 0), [scope, words, all, listed, desc]); // eslint-disable-line react-hooks/exhaustive-deps
  // one rebind at a time. The keys stay enabled meanwhile, so the one in focus keeps the focus
  const busy = useRef(false);
  /** Write the keys the player pressed to the mod's ini. The list reads itself again when the keys change. */
  const rebind = async (m: ModKeyList, r: KeyRow, l: KeyLine, binding: string) => {
    if (busy.current) return;
    busy.current = true;
    try {
      const edit = await modKeys.rebind(game, m.modId, { ini: r.ini, section: r.section, field: l.field, index: l.index }, binding);
      recordEdit(game, m.modId, edit, t("That's already the key"), t("Changed the key"));
    } catch (e) { onSay(errorText(e), true); } finally { busy.current = false; }
  };

  // on the first mod's first key once the list is read, so arrows and the D-pad move from there
  const ready = !!list;
  useEffect(() => {
    if (!ready) return;
    const timer = window.setTimeout(() => root.current?.querySelector<HTMLElement>(".ov-kmod .ke-chip")?.focus({ preventScroll: true }), 80);
    return () => window.clearTimeout(timer);
  }, [ready]);
  /** Enter in the search: on to the first key found. After the key is done, so the same Enter does nothing more. */
  const toFirst = () => window.setTimeout(() => root.current?.querySelector<HTMLElement>(".ov-kmod .ke-chip")?.focus(), 0);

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
    <p className="muted ov-empty">{t("None of the mods that are on has keys.")}</p>
  ) : scope === "all" ? null : !showing.length ? (
    <div className="ov-empty"><p className="muted">{t("None of the mods showing now has keys. Turn one on in My mods.")}</p>
      <Button size="sm" icon="mods" onClick={onMine} title={t("Your characters and their mods (Tab switches)")}>{t("My mods")}</Button></div>
  ) : !listed.length ? (
    <div className="ov-empty"><p className="muted">{t("You left the mods showing now out of the list.")}</p>
      <Button size="sm" icon="settings" onClick={onSettings} title={t("Choose which mods the key list shows. Opens Settings › In game in the main gachamod window")}>{t("Choose mods")}</Button></div>
  ) : null;

  return (
    <div className="ov-page ov-scroll ov-keys" ref={root}>
      {empty ?? (
        <>
          <div className="ov-kbar">
            <SearchField value={q} onChange={setQ} placeholder={t("Search")} title={t("Find a character, mod, key, or what a key does")} onEnter={toFirst} />
            <Segmented<Scope> size="sm" label={t("Which mods")} value={scope} onChange={(v) => void scopePref.set(v)} options={[
              { value: "here", label: t("On screen"), title: t("The mods of the characters on screen now") },
              { value: "all", label: t("All mods"), title: t("Every mod that is on, also skins on standby and mods you left out of the key list") },
            ]} />
          </div>
          {!groups.length && <p className="muted ov-none">{t("No character, mod, or key matches that.")}</p>}
          {elsewhere > 0 && (
            <p className="muted ov-khidden">
              {tn(elsewhere, "{n} more mod matches in All mods.", "{n} more mods match in All mods.")}
              <Button size="sm" variant="ghost" onClick={() => void scopePref.set("all")} title={t("Search every mod that is on")}>{t("All mods")}</Button>
            </p>
          )}
          {groups.map((g) => (
            <section key={g.name} className="ov-kwho">
              <h2 className="ov-kwho-h">
                {g.other ? <span className="ov-who-i"><Icon name="mods" /></span> : <Portrait game={game} name={g.name} size={30} />}
                <span>{g.name}</span>
              </h2>
              <div className="ov-kgrid">
                {g.mods.map((m, i) => <KeyCard key={m.modId} m={m} i={i} desc={desc.get(m.modId)} blur={blurOf(m.modId, m.name)} onBinding={(r, l, b) => void rebind(m, r, l, b)} />)}
              </div>
            </section>
          ))}
          {hidden > 0 && !words && scope === "here" && (
            <p className="muted ov-khidden">
              {tn(hidden, "{n} mod showing now isn't listed: you left it out.", "{n} mods showing now aren't listed: you left them out.")}
              <Button size="sm" variant="ghost" onClick={onSettings} title={t("Choose which mods the key list shows. Opens Settings › In game in the main gachamod window")}>{t("Choose mods")}</Button>
            </p>
          )}
        </>
      )}
    </div>
  );
}

function KeyCard({ m, i, desc, blur, onBinding }: { m: ModKeyList; i: number; desc: DescKey[] | undefined; blur: boolean; onBinding: (r: KeyRow, l: KeyLine, binding: string) => void }) {
  return (
    <div className="ov-kmod" role="group" aria-label={t("Keys of {name}", { name: m.name })} style={{ "--i": Math.min(i, 16) } as React.CSSProperties}>
      <div className="ov-kmod-h">
        <span className={`ov-kpic${blur ? " blur" : ""}`}><TilePic preview={m.preview} thumb={m.thumb} /></span>
        <span className="ov-kmod-t">
          <span className="ov-kmod-n">{m.name}</span>
          {m.ownHelp && m.helpKey && <span className="ov-kmod-s">{t("Has a key menu ({key})", { key: m.helpKey })}</span>}
        </span>
      </div>
      <ul className="ov-krows">
        {m.rows.map((r, n) => {
          const note = rowNote(r);
          const said = descName(r, desc);
          return (
            <li key={n}>
              <span className="ov-kchips">
                {r.lines.map((l) => (
                  <span key={`${l.field}-${l.index}`} className="ke-line">
                    {l.field === "back" && <span className="ke-back hint" title={t("Steps back through the looks")}>{t("Back")}</span>}
                    <KeyChip line={l} onBinding={(b) => onBinding(r, l, b)} />
                  </span>
                ))}
              </span>
              <span className="ov-kwhat" title={said ? [t("The mod's page says: {what}", { what: said }), r.what, rowTip(r, m.character)].filter(Boolean).join(". ") : rowTip(r, m.character)}>
                {said ?? r.what}{note && <span className="ov-knote">{note}</span>}
              </span>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
