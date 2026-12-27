// Settings > In game > Switch skins in game: pick a character's skin while playing and it changes at once, without a reload
// (gacha-core live.rs, docs/ingame.md). One switch turns it on or off for every character; on by default. Every game has it with the menu over the game; the menu the game draws is a tester
// option outside Zenless Zone Zero, Genshin Impact, Star Rail and Honkai Impact 3rd (live.rs drawn_menu_open). Owner: INGAME area.
import { useState } from "react";
import { type GameId, type LiveGroup, type LiveMod, type MenuSettings } from "../../lib/api";
import { Badge, Button, Fill, IconButton, Panel, Segmented, Skeleton, Toggle } from "../../ui/kit";
import { useProgress } from "../../lib/progress";
import { KeyClashNote } from "./KeyClash";
import { MenuKeyFields } from "./MenuKeyFields";
import { Icon } from "../../ui/Icon";
import { CharLink } from "../../ui/Links";
import { makeLive, patchMenu, pickLive, reloadLive, setAll, setTester, stopLive, useLive, useLiveError } from "./data";
import "./ingame.css";
import { TilePic, useAdultView } from "./TilePic";
import { notLoadedTip } from "./reloadLine";
import { autoReloadPref } from "../../lib/reload";
import { go, goIn, reloadKeyOf, useGames } from "../../lib/store";
import { openGameCheck } from "../../lib/feedback";
import { AdminRow } from "../settings/Feedback";
import { menuHandler } from "../../ui/ContextMenu";
import { gameName } from "../../lib/games";
import { t, tn } from "../../lib/i18n";
import type { NsfwMode } from "../../lib/prefs";
import { CAN_TEST, useTesting } from "../../lib/testing";


export function InGamePanel({ game }: { game: GameId }) {
  const info = useLive(game);
  const viewOf = useAdultView(game);
  const name = gameName(useGames().find((g) => g.id === game)) || t("this game");
  const [busy, setBusy] = useState<string | null>(null);
  const run = async (key: string, job: () => Promise<unknown>) => { setBusy(key); try { await job(); } finally { setBusy(null); } };
  const error = useLiveError(game);
  // how many mods got their gates written (or taken out) so far
  const switching = useProgress("live_set_all");
  const adding = useProgress("live_add");

  if (error) {
    return (
      <Panel title={t("Switch skins in game")} icon="swap">
        <p className="hint row"><span>{t("Couldn't read the game's skins: {error}", { error })}</span>
          <Button size="sm" icon="refresh" busy={busy === "retry"} onClick={() => void run("retry", () => reloadLive(game))} title={t("Read the game's skins again")}>{t("Try again")}</Button></p>
      </Panel>
    );
  }

  // one switch: on, every character's skins stay loaded and the menu key works; off, none of it shows
  const on = !!info?.all;
  return (
    <Panel title={t("Switch skins in game")} icon="swap" count={info?.groups.length || undefined}>
      {info && (
        <div className="live-all">
          <Toggle checked={on} disabled={!!busy} onChange={(v) => void run("all", () => setAll(game, v))} label={t("Pick skins with {key} while you play", { key: info.menu.key })}
            title={t("A skin you pick shows at once, without pressing {key}. With many mods the game takes longer to load.", { key: reloadKeyOf(game) })} />
          {busy === "all" && <Fill value={switching} />}
        </div>
      )}
      {on && info?.blocked && <Blocked game={game} menu={info.menu} drawn={info.allowed} />}
      {on && <KeyClashNote game={game} />}
      {on && info && <MenuOptions game={game} name={name} menu={info.menu} drawn={info.allowed} checked={info.checked} />}
      {info === null && <div className="live-list"><Skeleton h="4.5rem" /><Skeleton h="4.5rem" /></div>}
      {info && info.groups.length > 0 && (
        <div className="live-list">
          {info.groups.map((g) => (
            <LiveRow key={g.group} game={game} g={g} blocked={info.blocked} busy={busy} run={run} viewOf={viewOf} />
          ))}
        </div>
      )}
      {on && info && info.ready.length > 0 && (
        <>
          <h3 className="live-h">{info.groups.length ? t("More characters with several skins") : t("Characters with several skins")}</h3>
          <div className="live-ready">
            {info.ready.map((r) => {
              const live = info.groups.some((g) => g.character.toLowerCase() === r.character.toLowerCase());
              return (
                <div key={r.character} className="live-ready-row">
                  <CharLink game={game} name={r.character} portrait />
                  <span className="hint">{live ? tn(r.mods.length, "{n} new mod", "{n} new mods") : tn(r.mods.length, "{n} mod", "{n} mods")}</span>
                  <span className="grow" />
                  <Button size="sm" variant={live ? "secondary" : "primary"} icon="swap" busy={busy === `add-${r.character}`} progress={adding} disabled={!!busy}
                    title={live ? t("Add {mods} to {character}'s live skins", { mods: r.mods.map((m) => m.name).join(", "), character: r.character })
                      : t("Pick which {character} mod shows while you play. The game reloads once to start", { character: r.character })}
                    onClick={() => void run(`add-${r.character}`, () => makeLive(game, r.mods.map((m) => m.modId), `${r.character}`))}>
                    {live ? t("Add to live skins") : t("Switch in game")}
                  </Button>
                </div>
              );
            })}
          </div>
        </>
      )}
      {on && info && !info.groups.length && !info.ready.length && (
        <p className="hint row"><span>{t("No character has two or more mods yet, so there's nothing to switch.")}</span>
          <Button size="sm" variant="ghost" icon="mods" onClick={() => goIn(game, { view: "library" })} title={t("Opens Mods for this game")}>{t("View mods")}</Button></p>
      )}
    </Panel>
  );
}

/** The game runs as administrator and gachamod doesn't: what that costs, and the setting that fixes it (restart now,
 *  or always, the same row as in Settings). */
function Blocked({ game, menu, drawn }: { game: GameId; menu: MenuSettings; drawn: boolean }) {
  return (
    <>
      <div className="live-blocked" role="status">
        <Icon name="warn" />
        <p>
          {drawn
            ? t("This game runs as administrator, so {key} opens the menu the game draws instead of the one over the game, and you press {reload} in the game after each change. Running gachamod as administrator fixes this.", { key: menu.key, reload: reloadKeyOf(game) })
            : t("This game runs as administrator, so {key} can't open the menu over the game, and you press {reload} in the game after each change. Running gachamod as administrator fixes this.", { key: menu.key, reload: reloadKeyOf(game) })}
        </p>
      </div>
      <AdminRow />
    </>
  );
}

/** How the menu opens while playing: gachamod's window over the game, or the plainer one the game draws. `drawn`: the
 *  game has the drawn menu (live.rs drawn_menu_open, or tester options on); `checked`: it has it without tester
 *  options, so it isn't marked as one. */
function MenuOptions({ game, name, menu, drawn, checked }:
  { game: GameId; name: string; menu: MenuSettings; drawn: boolean; checked: boolean }) {
  // each change starts from the one before it, so quick changes don't put each other back
  const set = (patch: Partial<MenuSettings>) => void patchMenu(game, menu, patch);
  const testing = useTesting();
  return (
    <div className="live-menu">
      {drawn && (
        <div className="live-menu-row">
          <span className="live-menu-l">{t("Menu while you play")}</span>
          <Segmented label={t("Menu while you play")} size="sm" value={menu.style} onChange={(style) => set({ style })} options={[
            { value: "window", label: t("Over the game"), title: t("Has pictures and search. Needs borderless or windowed mode") },
            { value: "game", label: t("Inside the game"), title: checked || !CAN_TEST ? t("A plainer menu the game draws itself. Works in exclusive fullscreen")
              : t("A plainer menu the game draws itself. Works in exclusive fullscreen. A tester option in {game}", { game: name }) },
          ]} />
          {CAN_TEST && !checked && <Badge tone="info" onClick={openGameCheck}
            title={t("In {game} the menu the game draws is a tester option. Click to test it and send me what worked", { game: name })}>{t("Tester option")}</Badge>}
        </div>
      )}
      <MenuKeyFields game={game} menu={menu} />

      {!drawn && !(CAN_TEST && testing) && <p className="hint">{t("The menu over the game needs borderless or windowed mode.")}</p>}
      {CAN_TEST && testing && !drawn && (
        <p className="hint row"><span>{t("The menu over the game needs borderless or windowed mode. For exclusive fullscreen, turn on tester options.")}</span>
          <Button size="sm" variant="ghost" icon="settings" onClick={() => void setTester(true)}
            title={t("Turns on tester options. gachamod asks first and says what they risk")}>{t("Tester options")}</Button></p>
      )}
      <p className="hint live-keys">
        <Button size="sm" variant="ghost" icon="keyboard" onClick={() => go({ view: "settings", section: "keylist" })} title={t("Opens Key list in game: the key, where it shows, and which mods it lists")}>{t("Key list settings")}</Button></p>
    </div>
  );
}

function LiveRow({ game, g, blocked, busy, run, viewOf }: { game: GameId; g: LiveGroup; blocked: boolean; busy: string | null; run: (k: string, job: () => Promise<unknown>) => Promise<void>;
  viewOf: (modId: string, name: string) => NsfwMode }) {
  const pick = (slot: number) => void run(`pick-${g.group}`, () => pickLive(game, g, slot));
  const auto = autoReloadPref(game).use() && !blocked;
  return (
    <div className="live-row">
      <div className="live-row-h">
        <CharLink game={game} name={g.character} portrait />
        {g.waiting && <span className="hint">
          {t("Shows after the game reloads mods ({key})", { key: reloadKeyOf(game) })}</span>}
        <span className="grow" />
        <IconButton size="sm" icon="x" label={t("Stop switching {name} in game. The skin showing stays on, the others turn off", { name: g.character })}
          disabled={!!busy} onClick={() => void run(`stop-${g.group}`, () => stopLive(game, g.mods.map((m) => m.modId), g.character))} />
      </div>
      <div className="live-chips" role="radiogroup" aria-label={t("{name}'s skin", { name: g.character })}>
        <button type="button" role="radio" aria-checked={g.active === 0} className={`live-chip${g.active === 0 ? " on" : ""}`}
          disabled={busy === `pick-${g.group}`} onClick={() => pick(0)}
          title={t("{name} without any of these skins", { name: g.character })}>
          <span className="live-thumb"><Icon name="block" /></span>
          <span className="live-chip-t">{t("No skin")}</span>
        </button>
        {g.mods.map((m) => <Chip key={m.modId} m={m} on={g.active === m.slot} busy={busy === `pick-${g.group}`} view={viewOf(m.modId, m.name)} onPick={() => pick(m.slot)}
          title={m.needsReload && m.enabled ? notLoadedTip(m.name, reloadKeyOf(game), auto) : t("Show {name}", { name: m.name })}
          onStop={() => void run(`stop-${g.group}`, () => stopLive(game, [m.modId], m.name))} />)}
      </div>
    </div>
  );
}

/** `title`: its tip while another one shows. */
function Chip({ m, on, busy, view, title, onPick, onStop }: { m: LiveMod; on: boolean; busy: boolean; view: NsfwMode; title: string; onPick: () => void; onStop: () => void }) {
  const menu = menuHandler(() => [
    { label: t("Show in game"), icon: "eye", disabled: on || busy, onClick: onPick },
    { label: t("View in Mods"), icon: "mods", onClick: () => go({ view: "library", modId: m.modId }) },
    { label: t("Stop switching this skin"), icon: "x", disabled: busy, title: t("Takes it out of the menu while you play"), onClick: onStop },
  ]);
  return (
    <button type="button" role="radio" aria-checked={on} className={`live-chip${on ? " on" : ""}${m.enabled ? "" : " is-off"}`} disabled={busy} onClick={onPick}
      onContextMenu={menu}
      title={on ? t("{name} is showing", { name: m.name }) : m.enabled ? title : t("{name} is off. Picking it turns it on, and it shows after the game reloads", { name: m.name })}>
      <span className={`live-thumb${view === "blur" ? " blur" : ""}`}><TilePic view={view} preview={m.preview} thumb={m.thumb} /></span>
      <span className="live-chip-t">{m.name}</span>
      {on && <Icon name="check" className="live-chip-on" />}
    </button>
  );
}
