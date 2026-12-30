// Changing one profile in the menu over the game (OverlayProfiles.tsx): its name, and its mods as the tiles My mods has,
// one character at a time, with a tick on the ones in it. Every press is saved. On the profile in use a press does what it
// does on My mods, so the game shows it. On another one only its list changes (profiles/actions.ts `setMembers`), and the
// game shows it once that profile is switched to. Owner: INGAME area.
import type { Mark } from "../fixes/marks";
import { useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { errorText, library, profiles, settings, type GameId, type ModEntry, type Profile } from "../../lib/api";
import { background } from "../../lib/clickWait";
import { record } from "../../lib/history";
import { stops, t, tn } from "../../lib/i18n";
import type { NsfwMode } from "../../lib/prefs";
import type { MenuEntry } from "../../ui/ContextMenu";
import { Icon } from "../../ui/Icon";
import { Button, IconButton, SearchField, Waiting } from "../../ui/kit";
import { Portrait } from "../../ui/Portrait";
import { RenameTitle } from "../../ui/Rename";
import { overlapping } from "../library/overlap";
import { renameProfile, setMembers } from "../profiles/actions";
import { onProfilesChanged, type useCharacters } from "../profiles/data";
import { ProfileIcon } from "../profiles/ProfileIcon";
import { NoneTile, Tile, tileOutfit, useFit, type TileState } from "./OverlayTiles";
import { noneOf, OTHER, type Who } from "./overlayWho";
import { copyShareCode } from "../modtools/shareCode";

/** What a press does while the profile is the one in use: the same as on My mods. */
export interface InUse {
  state: (w: Who, m: ModEntry) => TileState;
  /** The control the ring is on. */
  ring: string | null;
  press: (w: Who, m: ModEntry, keep: boolean) => void;
  bare: (w: Who) => void;
}

/** The mods that come out of a profile when `m` goes in, as turning it on would do: one that switches in game takes the
 *  place of the others that switch with it, any other one the place of what changes the same parts. `keep` (Shift): those
 *  stay. `inIt`: what the profile has before. */
export async function outFor(game: GameId, m: ModEntry, w: Who, all: ModEntry[], inIt: ReadonlySet<string>, keep: boolean): Promise<ModEntry[]> {
  const near = overlapping(m, all.map((o) => (o.enabled === inIt.has(o.id) ? o : { ...o, enabled: inIt.has(o.id) })));
  const live = new Set(w.group?.mods.map((x) => x.modId));
  const swaps = live.has(m.id) ? near.filter((o) => live.has(o.id)) : [], rest = near.filter((o) => !swaps.includes(o));
  if (keep || !rest.length || (await settings.get(`${game}.oneSkin`).catch(() => null)) === "0") return swaps;
  const same = await library.overlapping(game, [m.id], rest.map((o) => o.id)).catch(() => rest.map((o) => o.id));
  return [...swaps, ...rest.filter((o) => same.includes(o.id))];
}

export function ProfileMods({ game, p, only, everyone, mods, chars, inUse, way, naming, onNaming, viewOf, troubleOf, onBack, onSwitch, onDuplicate, onDelete, onSay }: {
  game: GameId; p: Profile;
  /** The game has no other profile, so this one can't go. */
  only: boolean;
  /** The characters in the order My mods has them. */
  everyone: Who[]; mods: ModEntry[]; chars: ReturnType<typeof useCharacters>;
  inUse: InUse;
  /** The game is on its way to this profile. */
  way: boolean;
  naming: boolean; onNaming: (on: boolean) => void;
  viewOf: (modId: string, name: string) => NsfwMode; troubleOf: (modId: string) => Mark | null;
  onBack: () => void; onSwitch: () => void; onDuplicate: () => void; onDelete: () => void;
  onSay: (text: string, bad?: boolean) => void;
}) {
  const [inIt, setInIt] = useState<ReadonlySet<string> | null>(null);
  const now = useRef(inIt);
  const put = (next: ReadonlySet<string> | null) => { now.current = next; setInIt(next); if (next) setFailed(null); };
  /** Why the list couldn't be read, while there is none to show. */
  const [failed, setFailed] = useState<string | null>(null);
  const [asks, setAsks] = useState(0);
  /** The presses on their way, one after the other. The list is read again once none is. */
  const jobs = useRef({ open: 0, last: Promise.resolve(), reads: 0 });
  useEffect(() => {
    put(null);
    if (p.active) return;
    let live = true;
    const read = () => {
      const n = ++jobs.current.reads, counts = () => live && !jobs.current.open && n === jobs.current.reads;
      profiles.members(p.id).then((ids) => { if (counts()) put(new Set(ids)); }, (e) => { if (!counts()) return; if (now.current) onSay(errorText(e), true); else setFailed(errorText(e)); });
    };
    read();
    const off = onProfilesChanged(game, read);
    return () => { live = false; off(); };
  }, [game, p.id, p.active, asks]); // eslint-disable-line react-hooks/exhaustive-deps

  const [q, setQ] = useState("");
  const [sel, setSel] = useState<string | null>(null);
  const words = q.trim().toLowerCase();
  const list = useMemo(() => {
    const byId = new Map(mods.map((m) => [m.id, m]));
    const hit = (s: string) => s.toLowerCase().includes(words);
    return everyone.map((w) => ({ w, all: [...(w.group?.mods.flatMap((x) => byId.get(x.modId) ?? []) ?? []), ...w.mods] }))
      .filter(({ all }) => all.length)
      .map((x) => (hit(x.w.name) ? x : { ...x, all: x.all.filter((m) => hit(m.name) || m.tags.some(hit)) })).filter(({ all }) => all.length);
  }, [everyone, mods, words]);
  const at = list.find((x) => x.w.name === sel) ?? list[0] ?? null;
  const state = (w: Who, m: ModEntry): TileState => (p.active ? inUse.state(w, m) : inIt?.has(m.id) ? "on" : "off");
  const wears = (x: { w: Who; all: ModEntry[] }) => x.all.filter((m) => state(x.w, m) !== "off");

  /** One change of the list: it shows from the press on, and what is wrong with it puts the list back. */
  const change = (ins: ModEntry[], outs: ModEntry[], also: () => Promise<ModEntry[]>) => {
    const next = new Set(now.current);
    outs.forEach((m) => next.delete(m.id));
    ins.forEach((m) => next.add(m.id));
    put(next);
    const j = jobs.current;
    j.open++;
    background(() => { j.last = j.last.then(async () => {
      try {
        // the ones an earlier press took out already aren't this one's
        const more = (await also()).filter((m) => now.current?.has(m.id));
        if (more.length) { const left = new Set(now.current); more.forEach((m) => left.delete(m.id)); put(left); }
        const gone = [...outs, ...more];
        await setMembers(game, p.id, ins, gone);
        const name = (ms: ModEntry[]) => ms.map((m) => m.name).join(", ");
        const base = ins.length ? t("Added {mods} to {profile}", { mods: name(ins), profile: p.name }) : t("Took {mods} out of {profile}", { mods: name(gone), profile: p.name });
        const label = more.length ? t("{label}, {notes}", { label: base, notes: more.map((o) => t("took out {name}", { name: o.name })).join(", ") }) : base;
        record({ label, undo: () => setMembers(game, p.id, gone, ins), redo: () => setMembers(game, p.id, ins, gone) }, true);
      } catch (e) { onSay(errorText(e), true); }
      if (!--j.open) profiles.members(p.id).then((ids) => { if (!j.open) put(new Set(ids)); }, () => {});
    }); });
  };
  const press = (w: Who, m: ModEntry, keep: boolean) => {
    if (p.active) { inUse.press(w, m, keep); return; }
    const before = now.current;
    if (!before) return;
    if (before.has(m.id)) change([], [m], async () => []); else change([m], [], () => outFor(game, m, w, mods, before, keep));
  };
  const bare = (x: { w: Who; all: ModEntry[] }) => { if (p.active) inUse.bare(x.w); else change([], wears(x), async () => []); };

  /** Shift does something else with it: two that switch in game never show together in a profile that isn't in use. */
  const keeps = (w: Who, m: ModEntry) => !!m.character && (p.active || !w.group?.mods.some((x) => x.modId === m.id));

  const root = useRef<HTMLDivElement>(null);
  const ready = p.active || !!inIt;
  // arrows and the D-pad start on the mods, or in the name of a profile just made. Switch to it goes away once pressed
  useEffect(() => {
    if (!ready || naming) return;
    const timer = window.setTimeout(() => {
      const a = document.activeElement;
      if (!a || a === document.body) (root.current?.querySelector<HTMLElement>(".ov-grid .ov-tile.on") ?? root.current?.querySelector<HTMLElement>(".ov-grid .ov-tile"))?.focus({ preventScroll: true });
    }, 80);
    return () => window.clearTimeout(timer);
  }, [ready, p.id, p.active, way]); // eslint-disable-line react-hooks/exhaustive-deps
  const [pane, fit] = useFit<HTMLElement>(at?.all.length ?? 0, `${p.id}|${at?.w.name}|${ready}`);
  const on = p.active ? list.reduce((n, x) => n + wears(x).length, 0) : inIt?.size ?? p.modCount;
  const menu = (w: Who, m: ModEntry): MenuEntry[] => [
    state(w, m) === "off" ? { label: t("Add to {name}", { name: p.name }), icon: "plus", keys: "Enter", onClick: () => press(w, m, false) }
      : { label: t("Remove from profile"), icon: "minus", keys: "Enter", onClick: () => press(w, m, false) },
  ];

  return (
    <div className="ov-pedit" ref={root}>
      <div className="ov-bar">
        <IconButton icon="left" label={t("Back")} title={t("Back to the profiles (Esc)")} onClick={onBack} pad="b" />
        <ProfileIcon profile={p} chars={chars} size={36} />
        <div className="ov-bar-t">
          <RenameTitle value={p.name} maxLength={60} label={t("Profile name")} onRename={(n) => void renameProfile(game, p, n)} editing={naming} onEditing={onNaming} />
          <span className="muted">{stops([tn(words ? p.modCount : on, "{n} mod", "{n} mods"), p.active ? t("In use, so the game shows what you pick") : t("Saved as you pick. Switch to it to see them in the game")])}</span>
        </div>
        {!p.active && <Button variant="primary" size="sm" icon="swap" onClick={onSwitch} disabled={way} title={t("Turns mods on and off to match {name}", { name: p.name })}>{way ? t("Switching") : t("Switch to it")}</Button>}
        <IconButton icon="edit" label={t("Rename")} onClick={() => onNaming(true)} />
        <IconButton icon="link" label={t("Copy share code")} onClick={() => void copyShareCode({ game, scope: "profile", profileId: p.id })} />
        <IconButton icon="copy" label={t("Duplicate")} title={t("Make a copy of this profile")} onClick={onDuplicate} />
        <IconButton icon="trash" label={t("Delete")} disabled={only} title={only ? t("The only profile can't be deleted") : t("Delete this profile. Your mods stay installed. Undo brings it back")} onClick={onDelete} />
      </div>
      {!ready && failed ? (
        <div className="ov-page ov-scroll">
          <div className="ov-empty bad">
            <p>{failed}</p>
            <Button size="sm" icon="refresh" onClick={() => { setFailed(null); setAsks((n) => n + 1); }}>{t("Try again")}</Button>
          </div>
        </div>
      ) : !ready ? <div className="ov-wait"><Waiting what={t("Reading the mods in {name}", { name: p.name })} /></div> : (
        <div className="ov-body">
          <div className="ov-side">
            <SearchField className="ov-find" value={q} onChange={setQ} title={t("Find a character or mod")}
              onEnter={() => window.setTimeout(() => root.current?.querySelector<HTMLElement>(".ov-grid .ov-tile")?.focus(), 0)} />
            {!list.length ? <p className="muted ov-none">{words ? t("No character or skin has that name.") : t("You have no mods for this game yet.")}</p> : (
              <nav className="ov-rail bar-quiet" aria-label={t("Characters")}>
                {list.map((x, i) => {
                  const has = wears(x);
                  return (
                    <button key={x.w.name} type="button" className={`ov-who${x === at ? " on" : ""}`} style={{ "--i": Math.min(i, 14) } as CSSProperties} aria-current={x === at} onClick={() => setSel(x.w.name)} onFocus={() => setSel(x.w.name)}>
                      {x.w.name === OTHER ? <span className="ov-who-i"><Icon name="mods" /></span> : <Portrait game={game} name={x.w.name} size={32} />}
                      <span className="ov-who-t">
                        <span className="ov-who-n">{x.w.name}</span>
                        <span className="ov-who-s"><span>{x.w.name === OTHER ? tn(has.length, "{n} mod", "{n} mods") : has.map((m) => m.name).join(", ") || t("No skin")}</span></span>
                      </span>
                      <span className="ov-who-c">{x.all.length}</span>
                    </button>
                  );
                })}
              </nav>
            )}
          </div>
          {at && (
            <main className="ov-pane ov-scroll" key={at.w.name} ref={pane}>
              <div className="ov-bar">
                <h2>{at.w.name}</h2>
                {at.w.name !== OTHER && !words && <NoneTile state={wears(at).length ? "off" : "on"} ring={inUse.ring === noneOf(at.w)} title={t("{name} without mods", { name: at.w.name })} onPick={() => bare(at)} />}
              </div>
              <div className="ov-grid" style={fit} role="group" aria-label={t("{name}'s mods", { name: at.w.name })}>
                {at.all.map((m, i) => {
                  const s = state(at.w, m);
                  return <Tile key={m.id} i={i} state={s} ring={p.active && inUse.ring === m.id} check shift={s === "off" && keeps(at.w, m)} name={m.name} preview={m.preview} thumb={m.thumb} view={viewOf(m.id, m.name)}
                    trouble={troubleOf(m.id)} wait={p.active && s === "wait"} outfit={tileOutfit(m)} onPick={(shift) => press(at.w, m, shift)} menu={() => menu(at.w, m)}
                    title={s !== "off" ? t("{mod} is in {profile}. Click to take it out", { mod: m.name, profile: p.name })
                      : keeps(at.w, m) ? t("Add {mod} to {profile}. Shift+click keeps {character}'s other mods in it", { mod: m.name, profile: p.name, character: m.character ?? "" })
                      : t("Add {mod} to {profile}", { mod: m.name, profile: p.name })} />;
                })}
              </div>
            </main>
          )}
        </div>
      )}
    </div>
  );
}
