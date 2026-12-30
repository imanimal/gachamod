// The Profiles tab of the menu over the game (Overlay.tsx): the game's profiles, the one in use marked, and a click,
// Enter, or A on one switches to it. Its live skins go to the game at once (overlay.rs overlay_profile) and the menu
// stays open here; mods that aren't live show after the game reloads, as in the app. Each has its hotkey beside it, which
// a click sets (profiles/HotkeyAsk.tsx), and a pencil that opens it (OverlayProfileMods.tsx). New ones are made below the
// list. All of it goes through the app's own functions, with Undo (profiles/actions.ts). Owner: INGAME area.
import type { Mark } from "../fixes/marks";
import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { errorText, skinMenu, switcher, type GameId, type ModEntry, type Profile } from "../../lib/api";
import { background } from "../../lib/clickWait";
import { sayF10 } from "../../lib/elevation";
import { loadsItself } from "../../lib/games";
import { stops, t, tb, tn } from "../../lib/i18n";
import type { NsfwMode } from "../../lib/prefs";
import { menuHandler, rare, type MenuEntry } from "../../ui/ContextMenu";
import { Icon } from "../../ui/Icon";
import { Button, IconButton, Waiting } from "../../ui/kit";
import { briefNotes, publish, summarize } from "../library/data";
import { deleteProfile, duplicateProfile, quickNewProfile, requestEdit, takeEditRequest, useEditRequest } from "../profiles/actions";
import { copyShareCode } from "../modtools/shareCode";
import { askHotkey } from "../profiles/HotkeyAsk";
import { ProfileIcon } from "../profiles/ProfileIcon";
import { profilesChanged, shownProfiles, useCharacters, useProfiles, useSwitching } from "../profiles/data";
import { reloadLive } from "./data";
import { noted } from "./lastSwitch";
import { ProfileMods, type InUse } from "./OverlayProfileMods";
import { useWishRing } from "./OverlayTiles";
import type { Who } from "./overlayWho";
import { Wishes } from "./wishes";

export function ProfilesTab({ game, everyone, mods, inUse: use, viewOf, troubleOf, editing, onEditing, onSay, onApp, onPaste }: {
  game: GameId;
  everyone: Who[]; mods: ModEntry[] | null; inUse: InUse; viewOf: (modId: string, name: string) => NsfwMode; troubleOf: (modId: string) => Mark | null;
  /** The profile that is open, by its id. */
  editing: number | null; onEditing: (id: number | null) => void;
  /** A line for the bottom of the menu: what the switch did, or why it failed. */
  onSay: (text: string, bad?: boolean) => void;
  /** Open one profile in gachamod's own window, or the page with all of them: hidden ones are only there. */
  onApp: (id: number | null) => void;
  /** Open the copied share code there: the import window is only there. */
  onPaste: () => void;
}) {
  const { list: all, error, reload } = useProfiles(game);
  const list = useMemo(() => shownProfiles(all), [all]);
  const chars = useCharacters(game);
  /** The profile that was clicked last is the one the player means: it shows as picked at once, one clicked in between is
   *  never sent, and what is left of an older one is dropped (live.rs `flush`). */
  const wishes = useRef<Wishes>(null!);
  wishes.current ??= new Wishes();
  useSyncExternalStore(wishes.current.subscribe, () => wishes.current.version);
  // (or a button of a message is switching to one)
  const wish = wishes.current.newest(), other = useSwitching(game), busy = wish ? Number(wish.at) : other?.id ?? null;
  /** The one just switched to, until the list has been read again. */
  const [sure, setSure] = useState<number | null>(null);
  useEffect(() => setSure(null), [list]);
  const inUse = busy ?? sure ?? list?.find((p) => p.active)?.id ?? null;
  const root = useRef<HTMLDivElement>(null);
  useWishRing(() => root.current?.querySelector<HTMLElement>(".ov-prof.busy"), busy !== null, busy);
  // the menu closes, or shows another tab: the last click still counts
  useEffect(() => {
    const now = () => wishes.current.hurry();
    window.addEventListener("blur", now);
    return () => { window.removeEventListener("blur", now); now(); };
  }, []);

  /** The name of the open one is a field. */
  const [naming, setNaming] = useState(false);
  const edit = (id: number | null, name = false) => { setNaming(name); onEditing(id); };
  // one just made or copied opens with its name to type
  const asked = useEditRequest();
  useEffect(() => {
    if (!asked || !all?.some((p) => p.id === asked.id)) return;
    takeEditRequest();
    edit(asked.id, asked.focus === "rename");
  }, [asked, all]); // eslint-disable-line react-hooks/exhaustive-deps
  const open = all?.find((p) => p.id === editing) ?? null;
  // it was taken away: Undo of making it, or a delete in gachamod's own window
  useEffect(() => { if (all && editing !== null && !open) onEditing(null); }, [all, editing, open]); // eslint-disable-line react-hooks/exhaustive-deps
  /** The game has no other: it can't go. */
  const only = (all?.length ?? 0) < 2;
  const make = (start: "now" | "empty") => quickNewProfile(game, start);
  const drop = async (p: Profile) => { if (await deleteProfile(game, p, all)) onEditing(null); };

  // on the profile in use once the list is read, or the one that was open, so arrows and the D-pad move from there
  const left = useRef<number | null>(null);
  if (open) left.current = open.id;
  const ready = !!list && !open;
  useEffect(() => {
    if (!ready) return;
    const timer = window.setTimeout(() => {
      const el = root.current?.querySelector<HTMLElement>(`.ov-prof[data-id="${left.current}"]`) ?? root.current?.querySelector<HTMLElement>(".ov-prof.on") ?? root.current?.querySelector<HTMLElement>(".ov-prof");
      el?.focus({ preventScroll: true });
    }, 80);
    return () => window.clearTimeout(timer);
  }, [ready]);

  const pick = (p: Profile) => {
    if (inUse === p.id) return;
    background(() => wishes.current.ask({ lane: "profiles", at: String(p.id), slot: p.id, swift: true, send: (is) => activate(p, is) }));
  };
  const activate = async (p: Profile, { counts, last }: { counts: () => boolean; last: () => boolean }) => {
    try {
      const r = await noted({ game, kind: "skin", modId: null }, `profile ${p.name}`, () => skinMenu.profile(game, p.id), (x) => [`${x.change.changed.length} mods changed`, ...x.change.notes].join(", "));
      publish(game, r.change);
      profilesChanged(game);
      await reloadLive(game);
      // a game that loads its mods itself takes seconds for new ones: the profile is in use once they show
      const why = loadsItself(game) ? await wishes.current.unless({ last }, switcher.shown(game)) : null;
      if (!counts()) return;
      setSure(p.id);
      if (why) { onSay(t("{note}.", { note: tb(why) }), true); return; }
      const notes = briefNotes(sayF10(r.change.notes)).map(tb);
      const changed = r.change.changed.length ? summarize(r.change, false) : t("No mods needed changing");
      onSay(stops([t("Switched to {name}", { name: p.name }), changed, ...notes], true));
    } catch (e) {
      if (counts()) onSay(errorText(e), true);
      throw e;
    }
  };

  const menu = (p: Profile): MenuEntry[] => [
    { header: p.name },
    { label: inUse === p.id ? t("On now") : t("Switch to {name}", { name: p.name }), icon: inUse === p.id ? "check" : "swap", keys: inUse === p.id ? undefined : "Enter", disabled: inUse === p.id, onClick: () => pick(p) },
    { label: t("Pick the mods"), icon: "mods", onClick: () => edit(p.id) },
    { label: t("Copy share code"), icon: "link", onClick: () => void copyShareCode({ game, scope: "profile", profileId: p.id }) },
    { label: t("Rename"), icon: "edit", keys: "F2", onClick: () => requestEdit(p.id, "rename") },
    { label: p.hotkey ? t("Hotkey: {key}", { key: p.hotkey }) : t("Set a hotkey"), icon: "keyboard", onClick: () => askHotkey(game, p) },
    ...rare({ label: t("Duplicate"), icon: "copy", onClick: () => void duplicateProfile(game, p) }),
    { label: t("Open in gachamod"), icon: "expand", onClick: () => onApp(p.id) },
    "-",
    { label: t("Delete"), icon: "trash", danger: true, keys: "Del", disabled: only, title: only ? t("The only profile can't be deleted") : t("Your mods stay installed. Undo brings it back"), onClick: () => void drop(p) },
  ];

  if (error && !list?.length) {
    return (
      <div className="ov-page ov-scroll">
        <div className="ov-empty bad">
          <p>{error}</p>
          <Button size="sm" icon="refresh" onClick={reload} title={t("Read the profiles again")}>{t("Try again")}</Button>
        </div>
      </div>
    );
  }
  if (!list) return <div className="ov-wait"><Waiting what={t("Reading profiles")} /></div>;
  if (open) {
    if (!mods) return <div className="ov-wait"><Waiting what={t("Reading your mods")} /></div>;
    return <ProfileMods key={open.id} game={game} p={{ ...open, active: inUse === open.id && busy === null }} only={only} everyone={everyone} mods={mods} chars={chars} inUse={use} way={busy === open.id} naming={naming} onNaming={setNaming} viewOf={viewOf} troubleOf={troubleOf}
      onBack={() => onEditing(null)} onSwitch={() => pick(open)} onDuplicate={() => void duplicateProfile(game, open)} onDelete={() => void drop(open)} onSay={onSay} />;
  }

  return (
    <div className="ov-page ov-scroll ov-profs" ref={root}>
      {list.length < 2 && <p className="muted ov-prof-what">{t("A profile keeps a set of mods, to switch to all of them at once.")}</p>}
          <ul className="ov-prof-list" aria-label={t("Profiles")}>
            {list.map((p, i) => (
              <li key={p.id} style={{ "--i": Math.min(i, 16) } as React.CSSProperties} onContextMenu={menuHandler(() => menu(p))} onKeyDown={(e) => {
                if (e.key === "F2") { e.preventDefault(); requestEdit(p.id, "rename"); } else if (e.key === "Delete" && !only) { e.preventDefault(); void drop(p); }
              }}>
                <button type="button" data-id={p.id} className={`ov-prof${busy === p.id ? " way busy" : inUse === p.id ? " on" : ""}`} aria-pressed={inUse === p.id && busy === null}
                  onKeyDown={(e) => { if (e.key === "Enter" && e.repeat) e.preventDefault(); }} onClick={(e) => { if (e.detail < 2) pick(p); }}
                  title={inUse === p.id ? t("{name} is in use", { name: p.name }) : t("Switch to {name} (a click, Enter, or A)", { name: p.name })}>
                  <ProfileIcon profile={p} chars={chars} size={36} />
                  <span className="ov-prof-t">
                    <span className="ov-prof-n">{p.name}</span>
                    <span className="ov-prof-s">
                      {tn(p.modCount, "{n} mod", "{n} mods")}
                    </span>
                  </span>
                  {busy === p.id ? <span className="ov-prof-use">{t("Switching")}</span>
                    : inUse === p.id ? <span className="ov-prof-use"><Icon name="check" />{t("In use")}</span> : null}
                </button>
                <button type="button" className={`ov-prof-k${p.hotkey ? "" : " none"}`} onClick={() => askHotkey(game, p)}
                  title={p.hotkey ? t("{key} switches to {name} in game. Click to change it", { key: p.hotkey, name: p.name }) : t("A key combo that switches to it in game, like Ctrl+Alt+1")}>
                  {p.hotkey ? <kbd>{p.hotkey}</kbd> : <><Icon name="keyboard" />{t("Set a hotkey")}</>}
                </button>
                <IconButton icon="edit" label={t("Change {name}", { name: p.name })} title={t("Change the name and the mods")} onClick={() => edit(p.id)} />
              </li>
            ))}
          </ul>
          <div className="ov-prof-more">
            <Button size="sm" icon="plus" onClick={() => make("now")} title={t("Keeps the mods that are on now, and switches to it")}>{t("New profile from the mods on now")}</Button>
            <Button size="sm" icon="plus" onClick={() => make("empty")} title={t("Starts with no mods. The game changes when you switch to it")}>{t("New profile with no mods")}</Button>
            <Button size="sm" icon="paste" onClick={onPaste} title={t("Opens the code you copied in the main gachamod window. The menu closes")}>{t("Paste share code")}</Button>
            <Button size="sm" variant="ghost" icon="expand" onClick={() => onApp(null)} title={t("The Profiles page in the main gachamod window, with the hidden ones too. The menu closes")}>{t("Open in gachamod")}</Button>
          </div>
    </div>
  );
}
