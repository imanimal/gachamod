// The one sheet for a press that needs something first (lib/needs.ts): it names what the game lacks, gets it with one
// press, shows how far that is on the button, and then what was pressed goes on by itself. Closing it is a no: nothing
// comes back until the player asks. Owner: SHELL area.
import { useEffect, useRef, useSyncExternalStore, type CSSProperties } from "react";
import { Button, Dialog, formatBytes } from "../ui/kit";
import { GameBadge } from "../ui/GameBadge";
import { toast } from "../ui/toast";
import { background } from "../lib/clickWait";
import { artUrl, useGameArt } from "../lib/gameArt";
import { gameMeta, gameName, gameShort } from "../lib/games";
import { askToInstall, closeNeed, forgetNo, lackOf, pickNext, sayNo, tellKept, useNeed, waitsFor, type Need } from "../lib/needs";
import { installLoaders, lookAgain, lookedText, pickModsFolder, setupError, useSetup } from "../lib/setup";
import { useGames } from "../lib/store";
import type { GameState } from "../lib/api";
import { openExternal } from "../screens/browse/actions";
import { getQueue, subscribeQueue } from "../screens/browse/useQueue";
import { Catch, useGameDrop } from "../screens/first/Catch";
import { TILE, lookOf } from "../screens/first/looks";
import { What } from "../screens/first/What";
import { t, tb, tn } from "../lib/i18n";
import "../screens/first/first.css";

export function NeedSheet() {
  const need = useNeed();
  const g = useGames().find((x) => x.id === need?.game);
  const ready = !!g && !lackOf(g);
  // it has what it takes (set up here, or meanwhile by itself): on with what was pressed
  useEffect(() => {
    if (!need || !g || !ready) return;
    forgetNo(g.id);
    closeNeed();
    if (need.place === "install") pickNext(g.id);
    need.then(g);
  }, [need, g, ready]);
  if (!need || !g || ready) return null;
  return <Sheet key={`${need.game}|${need.place}`} need={need} g={g} />;
}

function Sheet({ need, g }: { need: Need; g: GameState }) {
  const setup = useSetup();
  const lack = lackOf(g)!;
  const box = useRef<HTMLDivElement>(null);
  const over = useGameDrop(box);
  /** Closed by the player while it worked. */
  const left = useRef(false);
  const c = TILE[lookOf(g.theme)], art = useGameArt(g.gamebananaId), game = gameName(g);
  const loader = g.loaderUrl ?? gameMeta(g.id).loader?.url;
  const install = async () => {
    const list = await installLoaders([g.id], true);
    // closed meanwhile: say how it ended, and offer to go on instead of doing it unasked
    if (!left.current) return;
    const now = list?.find((x) => x.id === g.id);
    if (now && !lackOf(now)) toast(t("{game} is ready", { game }), false, need.place === "play" ? { label: t("Play"), run: () => need.then(now) } : undefined);
    else if (!list) toast(t("Couldn't install the mod loaders: {error}", { error: setupError() ?? "" }), true, { label: t("Try again"), run: () => void installLoaders([g.id]) });
  };
  const close = () => { left.current = true; closeNeed(); };
  const keeps = useSyncExternalStore(subscribeQueue, () => waitsFor(getQueue().items, g.id).length);
  const no = () => {
    sayNo(g.id, need.place);
    close();
    const kept = need.place === "install" ? waitsFor(getQueue().items, g.id) : [];
    if (!kept.length || setup.running) return;
    tellKept(kept);
    toast(kept.length === 1 && kept[0]!.req.meta.name ? t("{name} is kept in Downloads and goes in once {game} is set up", { name: kept[0]!.req.meta.name, game })
      : tn(kept.length, "{n} mod is kept in Downloads and goes in once {game} is set up", "{n} mods are kept in Downloads and go in once {game} is set up", { game }), "info",
      { label: t("Set up {game}", { game: gameShort(g) }), run: () => askToInstall(g.id) });
  };
  const { step } = setup;
  return (
    <Dialog size="sm" className="need" onClose={need.place === "install" ? no : close}
      title={lack === "loader" || lack === "own" ? t("{game} isn't set up for mods yet", { game }) : lack === "gone" ? t("Mods folder not found") : t("Where is {game}?", { game })}>
      <div ref={box} className="need-b">
      <div className="need-top" aria-hidden="true" style={{ "--t-bg": c.bg, "--art": artUrl(art) } as CSSProperties}><span className={`first-art${art ? " is-in" : ""}`} /><GameBadge game={g} size={64} /></div>
      {lack === "loader" && <p>{setup.running && step ? (step.total ? t("{step} ({done} of {total})", { step: tb(step.step), done: formatBytes(step.done), total: formatBytes(step.total) }) : tb(step.step)) : <What chosen={[g]} />}<br />{need.place === "play" ? t("Then the game starts.") : need.place === "open" ? t("Then the file opens.") : t("Then the mod goes in.")}</p>}
      {setup.error && !setup.running && <p className="first-err" role="alert">{setup.error}</p>}
      {lack === "loader" && <Button className="need-go" variant="primary" size="lg" icon={setup.error ? "refresh" : "zap"} autoFocus busy={setup.running} progress={step?.overall} style={{ "--far": step?.overall ?? 0 } as CSSProperties}
        onClick={() => { background(() => window.setTimeout(() => void install())); }}>{setup.error ? t("Try again") : t("Set up {game}", { game })}{setup.running && <span className="first-pct">{Math.floor((step?.overall ?? 0) * 100)}%</span>}</Button>}
      {lack === "game" && <Catch game={g} over={over} />}
      {lack === "own" && <>
        <p>{t("XXMI Launcher doesn't have one for this game. Put the loader's folder where you like, then pick the Mods folder in it.")}</p>
        {loader && <Button className="need-go" variant="primary" size="lg" icon="external" onClick={() => openExternal(loader)}>{gameMeta(g.id).loader?.label ?? t("Get the mod loader")}</Button>}
        <div className="need-acts"><Button icon="folder" onClick={() => void pickModsFolder(g.id)}>{t("Pick the Mods folder")}</Button></div>
      </>}
      {lack === "gone" && <>
        <p>{t("{folder} isn't there right now. If the folder is on a drive that isn't plugged in, plug the drive in.", { folder: g.modsDir ?? "" })}</p>
        <Button className="need-go" variant="primary" size="lg" icon="search" onClick={async () => { const r = await lookAgain(); if (!("games" in r)) toast(lookedText(r), "error" in r); else if (lackOf(r.games.find((x) => x.id === g.id) ?? g)) toast(t("Not found yet"), "info"); }}>{t("Look again")}</Button>
        <div className="need-acts"><Button icon="folder" onClick={() => void pickModsFolder(g.id)}>{t("Pick the Mods folder")}</Button></div>
      </>}
      <div className="need-acts">
        {need.without && <Button variant="ghost" icon="play" onClick={() => { const f = need.without!; no(); f(); }}>{t("Play without mods")}</Button>}
        {need.place === "install" && <Button variant="ghost" onClick={no} title={keeps ? t("The download stays in Downloads and goes in once the game is set up") : undefined}>{keeps ? t("Keep the mod for later") : t("Not now")}</Button>}
      </div>
      </div>
    </Dialog>
  );
}
