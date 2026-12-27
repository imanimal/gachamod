// Settings › In game for a game that only reads its mods when it starts: switching them while it runs, through a program in the game
// (gacha-core paks.rs): Silverium in Silver Palace, without a warning, and Anomaly in Neverness to Everness, with one plain line about
// what it is (owner, 2026-12-24). Owner: SETTINGS area.
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { Button, Toggle } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { toast } from "../../ui/toast";
import { errorText, games, shell, switcher, type GameState, type SwitcherStatus } from "../../lib/api";
import { gameShort } from "../../lib/games";
import { runsHere } from "../../lib/platform";
import { sentences, t } from "../../lib/i18n";
import { refreshGames } from "../../lib/store";
import { reloadLive, useLive } from "../ingame/data";
import { MenuKeyFields } from "../ingame/MenuKeyFields";
import { restartWithMods } from "../home/PlayButton";
import { AdminRow } from "./Feedback";
import { SetRow } from "./parts";

const SOURCES = { silverium: "https://github.com/Three2001/Silverium---open-source", loader: "https://github.com/ThirteenAG/Ultimate-ASI-Loader", anomaly: "https://github.com/AnomalyNTE/Anomaly",
  own: "https://github.com/imanimal/gachamod/tree/main/third-party/" };
const Note = ({ children }: { children: ReactNode }) => <div className="note t-warn" role="status"><Icon name="warn" /><span>{children}</span></div>;
const open = (url: string) => void shell.openUrl(url).catch((e) => toast(errorText(e), true));

export function Switcher({ game }: { game: GameState }) {
  const [st, setSt] = useState<SwitcherStatus | null>(null);
  const [part, setPart] = useState<number | null>(null); // of its files, while they load
  const id = game.id, name = gameShort(game), live = useLive(id), nte = id === "nte";
  // the skin menu's key goes with the switch
  const now = (s: SwitcherStatus) => { setSt(s); void reloadLive(id); };
  const look = useCallback(() => switcher.status(id).then(setSt, () => setSt(null)), [id]);
  // the game takes a while to come up, and the program in it a little longer
  useEffect(() => {
    void look();
    const off = games.onState(() => void look()), every = window.setInterval(() => void look(), 5000);
    return () => { window.clearInterval(every); void off.then((f) => f()); };
  }, [look]);
  useEffect(() => { const off = switcher.onProgress((p) => setPart((cur) => (cur === null ? cur : p.part))); return () => { void off.then((f) => f()); }; }, []);
  const flip = async (v: boolean) => {
    if (part !== null) return;
    if (v) setPart(0);
    try { now(await switcher.set(id, v)); if (nte) void refreshGames(); } catch (e) { toast(errorText(e), true); void look(); } finally { setPart(null); }
  };
  if (!runsHere("set-switcher")) return <p className="hint">{t("{game} only reads mods when it starts, so skins can't switch while it runs. Turn mods on and off here, then start the game again.", { game: name })}</p>;
  return (
    <>
      <div className="set-rows">
        <SetRow id="set-switcher" label={t("Switch skins while the game runs")}
          hint={part !== null ? t("Loading the files, {pct}%", { pct: Math.round(part * 100) }) : st?.on
            ? st.live ? t("Works in the running game. A mod you turn on or off changes at once.")
              : st.running ? t("Not working in the running game.")
              : t("Works from the next time you press Play.")
            : st?.unfit ? t("Anomaly didn't work with this version of the game, so your mods load when the game starts. Turn this on to try again.")
            : t("{game} only reads mods when it starts. This lets them switch in the running game.", { game: name })}>
          {!!st?.on && st.running && !st.live && <Button size="sm" icon="refresh" onClick={() => void restartWithMods(id)}>{t("Close it and play")}</Button>}
          <Toggle checked={!!st?.on || part !== null} disabled={!st || st.running} title={st?.running ? t("Close the game first") : undefined} onChange={(v) => void flip(v)} />
        </SetRow>
      </div>
      {st?.on && live && (
        <>
          <p className="hint">{t("Press {key} in the game to pick skins there.", { key: live.menu.key })}</p>
          <div className="live-menu"><MenuKeyFields game={id} menu={live.menu} /></div>
        </>
      )}
      {st?.on && live?.blocked && <><Note>{t("This game runs as administrator, so {key} can't open the menu over the game. Running gachamod as administrator fixes this.", { key: live.menu.key })}</Note><AdminRow /></>}
      {!!st?.live && st.out.length > 0 && <Note>{t("The game can't load these while it runs: {names}.", { names: st.out.map((m) => m.name).join(", ") })}</Note>}
      {nte && <p className="hint">{t("Anomaly is another program in the game, and the studio's rules forbid third-party tools.")}</p>}
      {nte && st?.on && <p className="hint">{sentences([t("At the first start Anomaly shows some notes in the game. Read and accept them there once."), t("The Insert key opens Anomaly's own window, which you don't need.")])}</p>}
      {nte && st?.on && <p className="hint">{t("Mods for menus, sounds or texts can need a new start of the game to show.")}</p>}
      {nte && st?.on && !st.drawsAll && <p className="hint">{t("Anomaly can't redraw Zero (F) from or to her original look while the game runs. Start the game with one of her mods on, and you can switch between them.")}</p>}
      {st?.on && <p className="hint">{nte ? t("Turning it off takes Anomaly out of the game's folder.") : t("Turning it off takes both files out of the game's folder.")}</p>}
      {st?.on && st.other && <Note>{t("Another mod loader is in the game's folder ({name}). Take it out with the app that put it there.", { name: st.other })}</Note>}
      <p className="hint">
        {nte ? <button type="button" className="qlink" onClick={() => open(SOURCES.anomaly)}>{t("Anomaly by {creator}", { creator: "AnomalyNTE" })}</button> : null}
        {nte ? st?.drawsAll && <>{", "}<button type="button" className="qlink" title={t("gachamod's build of the Mod Manager plugin, which can redraw every character. Opens the source")} onClick={() => open(`${SOURCES.own}anomaly`)}>{t("changes by gachamod")}</button></> : <>
          <button type="button" className="qlink" onClick={() => open(SOURCES.silverium)}>{t("Silverium by {creator}", { creator: "Three2001" })}</button>{", "}
          {st?.tellsWho && <><button type="button" className="qlink" title={t("gachamod's build of Silverium's runtime, which tells the F7 menu who you play. Opens the source")} onClick={() => open(`${SOURCES.own}silverium`)}>{t("changes by gachamod")}</button>{", "}</>}
          <button type="button" className="qlink" onClick={() => open(SOURCES.loader)}>{t("Ultimate ASI Loader by {creator}", { creator: "ThirteenAG" })}</button>
        </>}
      </p>
    </>
  );
}
