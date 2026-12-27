// Finding a game nothing on this PC names yet, without a file dialog: gachamod keeps looking while this shows, a start of
// the game gives it away (lib/setup.ts watchSetup hears it), and its shortcut, exe or folder can be dropped here. Picking
// the folder by hand comes last. The first start and the sheet of lib/needs.ts show it. Owner: SETTINGS/AI area.
import { useEffect, useState, type RefObject } from "react";
import { Button, Spinner } from "../../ui/kit";
import { addDropTarget } from "../../ui/DropZone";
import { toast } from "../../ui/toast";
import { gameName } from "../../lib/games";
import { adopt, adoptable, lookAgain, lookedText, pickGameFolder, recheck } from "../../lib/setup";
import type { GameState } from "../../lib/api";
import { t } from "../../lib/i18n";

/** How often it looks by itself. */
const EVERY_MS = 10_000;

/** Takes a game's shortcut, exe or folder dropped on `area`. True while one is held over it. */
export function useGameDrop(area: RefObject<HTMLElement | null>): boolean {
  const [over, setOver] = useState(false);
  useEffect(() => addDropTarget({ el: () => area.current, accepts: adoptable, onOver: setOver, onDrop: (paths) => void adopt(paths[0]!) }), [area]);
  return over;
}

/** `game`: the one that is wanted, null for any. `over`: something is held over the page (useGameDrop). */
export function Catch({ game, over }: { game: GameState | null; over: boolean }) {
  const [busy, setBusy] = useState(false);
  const [where, setWhere] = useState(false);
  useEffect(() => {
    const timer = window.setInterval(() => { if (!document.hidden) void recheck(true); }, EVERY_MS);
    return () => window.clearInterval(timer);
  }, []);
  const look = async () => {
    setBusy(true);
    const before = game?.gameDir;
    const r = await lookAgain();
    setBusy(false);
    if (!("games" in r)) toast(lookedText(r), "error" in r);
    else if (game ? !before && !r.games.find((g) => g.id === game.id)?.gameDir : !r.games.some((g) => g.gameDir)) toast(t("Not found yet. gachamod keeps looking"), "info");
  };
  return (
    <div className={`catch${over ? " is-over" : ""}`}>
      <p className="catch-say"><Spinner size={16} />{game ? t("Start {game} once and gachamod catches it.", { game: gameName(game) }) : t("Start your game once and gachamod catches it.")}</p>
      <p className="hint">{over ? t("Drop it here") : t("Or drop the game's shortcut, exe, or folder here.")}</p>
      <div className="row catch-acts">
        <Button size="sm" variant="ghost" icon="search" busy={busy} onClick={() => void look()}>{t("Look again")}</Button>
        {game && <Button size="sm" variant="ghost" icon="folder" onClick={() => void pickGameFolder(game.id)}>{t("Pick folder")}</Button>}
        <Button size="sm" variant="ghost" icon="info" aria-expanded={where} onClick={() => setWhere((w) => !w)}>{t("Where gachamod looked")}</Button>
      </div>
      {where && <p className="hint catch-where">{t("gachamod looks in HoYoPlay, the Wuthering Waves launcher, GRYPHLINK, Steam, Epic Games, and XXMI Launcher. Install a game and it shows up here.")}</p>}
    </div>
  );
}
