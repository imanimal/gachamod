// The Profiles tab of the menu over the game (Overlay.tsx): the game's profiles, the one in use marked, and a click,
// Enter, or A on one switches to it. Its live skins go to the game at once (overlay.rs overlay_profile) and the menu
// stays open here; mods that aren't live show after the game reloads, as in the app. Each has its hotkey beside it, which
// a click sets (profiles/HotkeyAsk.tsx). Owner: INGAME area.
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { errorText, skinMenu, type GameId, type Profile } from "../../lib/api";
import { background } from "../../lib/clickWait";
import { sayF10 } from "../../lib/elevation";
import { stops, t, tb, tn } from "../../lib/i18n";
import { menuHandler, type MenuEntry } from "../../ui/ContextMenu";
import { Icon } from "../../ui/Icon";
import { Button, Waiting } from "../../ui/kit";
import { briefNotes, publish, summarize } from "../library/data";
import { askHotkey } from "../profiles/HotkeyAsk";
import { ProfileIcon } from "../profiles/ProfileIcon";
import { profilesChanged, useCharacters, useProfiles } from "../profiles/data";
import { reloadLive } from "./data";
import { useWishRing } from "./OverlayTiles";
import { Wishes } from "./wishes";

export function ProfilesTab({ game, onSay, onMake, onEdit }: {
  game: GameId;
  /** A line for the bottom of the menu: what the switch did, or why it failed. */
  onSay: (text: string, bad?: boolean) => void;
  /** Make or change profiles in gachamod's own window. */
  onMake: () => void;
  /** Open one profile there. */
  onEdit: (id: number) => void;
}) {
  const { list, error, reload } = useProfiles(game);
  const chars = useCharacters(game);
  /** The profile that was clicked last is the one the player means: it shows as picked at once, one clicked in between is
   *  never sent, and what is left of an older one is dropped (live.rs `flush`). */
  const wishes = useRef<Wishes>(null!);
  wishes.current ??= new Wishes();
  useSyncExternalStore(wishes.current.subscribe, () => wishes.current.version);
  const wish = wishes.current.newest(), busy = wish ? Number(wish.at) : null;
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

  // on the profile in use once the list is read, so arrows and the D-pad move from there
  const ready = !!list;
  useEffect(() => {
    if (!ready) return;
    const timer = window.setTimeout(() => {
      const el = root.current?.querySelector<HTMLElement>(".ov-prof.on") ?? root.current?.querySelector<HTMLElement>(".ov-prof");
      el?.focus({ preventScroll: true });
    }, 80);
    return () => window.clearTimeout(timer);
  }, [ready]);

  const pick = (p: Profile) => {
    if (inUse === p.id) return;
    background(() => wishes.current.ask({ lane: "profiles", at: String(p.id), slot: p.id, swift: true, send: (is) => activate(p, is.counts) }));
  };
  const activate = async (p: Profile, counts: () => boolean) => {
    try {
      const r = await skinMenu.profile(game, p.id);
      publish(game, r.change);
      if (counts()) setSure(p.id);
      profilesChanged(game);
      await reloadLive(game);
      if (!counts()) return;
      const notes = briefNotes(sayF10(r.change.notes)).map(tb);
      const changed = r.change.changed.length ? summarize(r.change, false) : t("No mods needed changing");
      const after = r.varsPending ? [t("Mod options apply after you close the game")] : [];
      onSay(stops([t("Switched to {name}", { name: p.name }), changed, ...after, ...notes], true));
    } catch (e) {
      if (counts()) onSay(errorText(e), true);
      throw e;
    }
  };

  const menu = (p: Profile): MenuEntry[] => [
    { header: p.name },
    { label: inUse === p.id ? t("On now") : t("Switch to {name}", { name: p.name }), icon: inUse === p.id ? "check" : "swap", keys: inUse === p.id ? undefined : "Enter", disabled: inUse === p.id, onClick: () => pick(p) },
    { label: p.hotkey ? t("Hotkey: {key}", { key: p.hotkey }) : t("Set a hotkey"), icon: "keyboard", onClick: () => askHotkey(game, p) },
    { label: t("Open in gachamod"), icon: "expand", onClick: () => onEdit(p.id) },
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

  return (
    <div className="ov-page ov-scroll ov-profs" ref={root}>
      {!list.length ? (
        <div className="ov-empty"><p className="muted">{t("This game has no profiles yet. A profile keeps a set of mods to switch to at once.")}</p>
          <Button size="sm" icon="profiles" onClick={onMake} title={t("Opens Profiles in the main gachamod window")}>{t("Make a profile")}</Button></div>
      ) : (
        <>
          <ul className="ov-prof-list" aria-label={t("Profiles")}>
            {list.map((p, i) => (
              <li key={p.id} style={{ "--i": Math.min(i, 16) } as React.CSSProperties} onContextMenu={menuHandler(() => menu(p))}>
                <button type="button" className={`ov-prof${busy === p.id ? " way busy" : inUse === p.id ? " on" : ""}`} aria-pressed={inUse === p.id && busy === null}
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
              </li>
            ))}
          </ul>
          <p className="muted ov-prof-more">
            <Button size="sm" variant="ghost" icon="profiles" onClick={onMake} title={t("Opens Profiles in the main gachamod window")}>{t("Change profiles")}</Button>
          </p>
        </>
      )}
    </div>
  );
}
