// The Profiles tab of the menu over the game (Overlay.tsx): the game's profiles, the one in use marked, and a click,
// Enter, or A on one switches to it. Its live skins go to the game at once (overlay.rs overlay_profile) and the menu
// stays open here; mods that aren't live show after the game reloads, as in the app. Owner: INGAME area.
import { useEffect, useRef, useState } from "react";
import { errorText, skinMenu, type GameId, type Profile } from "../../lib/api";
import { sayF10 } from "../../lib/elevation";
import { stops, t, tb, tn } from "../../lib/i18n";
import { Icon } from "../../ui/Icon";
import { Button, Waiting } from "../../ui/kit";
import { briefNotes, publish, summarize } from "../library/data";
import { ProfileIcon } from "../profiles/ProfileIcon";
import { profilesChanged, useCharacters, useProfiles } from "../profiles/data";
import { reloadLive } from "./data";

export function ProfilesTab({ game, onSay, onMake }: {
  game: GameId;
  /** A line for the bottom of the menu: what the switch did, or why it failed. */
  onSay: (text: string, bad?: boolean) => void;
  /** Make or change profiles in gachamod's own window. */
  onMake: () => void;
}) {
  const { list, error, reload } = useProfiles(game);
  const chars = useCharacters(game);
  const [busy, setBusy] = useState<number | null>(null);
  const root = useRef<HTMLDivElement>(null);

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

  const pick = async (p: Profile) => {
    if (busy !== null || p.active) return;
    setBusy(p.id);
    try {
      const r = await skinMenu.profile(game, p.id);
      publish(game, r.change);
      profilesChanged(game);
      void reloadLive(game);
      const notes = briefNotes(sayF10(r.change.notes)).map(tb);
      const changed = r.change.changed.length ? summarize(r.change, false) : t("No mods needed changing");
      const after = r.varsPending ? [t("Mod options apply after you close the game")] : [];
      onSay(stops([t("Switched to {name}", { name: p.name }), changed, ...after, ...notes]));
    } catch (e) {
      onSay(errorText(e), true);
    } finally {
      setBusy(null);
    }
  };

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
              <li key={p.id} style={{ "--i": Math.min(i, 16) } as React.CSSProperties}>
                <button type="button" className={`ov-prof${p.active ? " on" : ""}${busy === p.id ? " busy" : ""}`} aria-pressed={p.active}
                  disabled={busy !== null && busy !== p.id} onClick={() => void pick(p)}
                  title={p.active ? t("{name} is in use", { name: p.name }) : t("Switch to {name} (a click, Enter, or A)", { name: p.name })}>
                  <ProfileIcon profile={p} chars={chars} size={36} />
                  <span className="ov-prof-t">
                    <span className="ov-prof-n">{p.name}</span>
                    <span className="ov-prof-s">
                      {tn(p.modCount, "{n} mod", "{n} mods")}
                      {p.hotkey && <span className="ov-prof-k">{p.hotkey}</span>}
                    </span>
                  </span>
                  {p.active ? <span className="ov-prof-use"><Icon name="check" />{t("In use")}</span>
                    : busy === p.id ? <span className="ov-prof-use">{t("Switching")}</span> : null}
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
