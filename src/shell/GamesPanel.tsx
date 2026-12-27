// The list of games, behind the game card in the sidebar and the game's name in the title bar: switch with a click, drag into another
// order (the first ones have an icon in the sidebar), hide one, add a hidden one again. A right-click has everything else for a game.
// Owner: SHELL area.
import type { MouseEvent as ReactMouseEvent } from "react";
import type { GameId, GameState } from "../lib/api";
import { gameName, gameShort } from "../lib/games";
import { hasMods } from "../lib/setup";
import { t, tn } from "../lib/i18n";
import { go, onlyGame, setGame, useDailyGames, useGame, useGames } from "../lib/store";
import { menuFor, openMenu } from "../ui/ContextMenu";
import { moveMenu, useDragSort } from "../ui/dragSort";
import { GameBadge } from "../ui/GameBadge";
import { Icon } from "../ui/Icon";
import { IconButton } from "../ui/kit";
import { Popover } from "../ui/Popover";
import { focusGame, hideGame, orderGames, showGame } from "./commands";

/** What a game's line under its name says. */
export const gameSays = (g: GameState) => g.running ? t("Running") : g.modCount ? tn(g.modCount, "{on} of {n} mod on", "{on} of {n} mods on", { on: g.enabledCount }) : t("No mods yet");

export function GamesPanel({ anchor, onClose }: { anchor: HTMLElement; onClose: () => void }) {
  const cur = useGame(), all = useGames(), few = useDailyGames();
  const list = all.filter((g) => g.shown || g.id === cur?.id), only = onlyGame();
  // hidden, and on this PC
  const away = all.filter((g) => !list.includes(g) && (g.gameDir || hasMods(g)));
  const sort = useDragSort<GameId>(list.map((g) => g.id), orderGames, list.length < 2);
  const menu = (g: GameState) => (e: ReactMouseEvent) => {
    e.preventDefault(); e.stopPropagation();
    const at = e.type === "contextmenu" ? { x: e.clientX, y: e.clientY } : (() => { const r = e.currentTarget.getBoundingClientRect(); return { x: r.left, y: r.bottom + 4 }; })();
    openMenu(at, [...menuFor("game", { id: g.id }), list.length > 1 && "-", ...(list.length > 1 ? moveMenu(sort, g.id) : [])]);
  };
  return (
    <Popover anchor={anchor} onClose={onClose} label={t("Games")} align="start" width="20em" stay>
      <div className="gp">
        <div ref={sort.ref} className="gp-list">
          {list.map((g) => (
            <div key={g.id} className={`gp-row${g.id === cur?.id ? " is-on" : ""}`} onContextMenu={menu(g)} {...sort.item(g.id)}>
              <button type="button" className="gp-go" aria-pressed={g.id === cur?.id} onClick={() => { setGame(g.id); onClose(); }}>
                {list.length > 1 && <Icon name="grip" className="gp-grip" />}
                <GameBadge game={g} size={30} />
                <span className="gp-t"><b>{gameName(g)}</b><small className={g.running ? "is-run" : undefined}>{gameSays(g)}</small></span>
                {g.id === cur?.id && <Icon name="check" className="gp-check" />}
              </button>
              <span className="gp-acts">
                {list.length > 1 && <IconButton size="sm" icon="hide" label={t("Hide {game}. Mods and settings stay", { game: gameShort(g) })} onClick={() => void hideGame(g.id)} />}
                <IconButton size="sm" icon="more" label={t("More for {game}", { game: gameShort(g) })} onClick={menu(g)} />
              </span>
            </div>
          ))}
        </div>
        {only && few.length < list.length && <button type="button" className="gp-add" onClick={() => focusGame(null)}><Icon name="eye" /><span>{t("Show all games")}</span></button>}
        {away.length > 0 && <>
          <h3 className="gp-h">{t("Hidden")}</h3>
          {away.map((g) => (
            <button key={g.id} type="button" className="gp-add" title={t("Add {game} to the list", { game: gameShort(g) })} onContextMenu={menu(g)} onClick={() => void showGame(g.id)}>
              <Icon name="plus" /><GameBadge game={g} size={22} /><span>{gameName(g)}</span>
            </button>
          ))}
        </>}
        <button type="button" className="gp-add" onClick={() => { onClose(); go({ view: "settings", section: "games" }); }}><Icon name="plus" /><span>{t("Another game")}</span></button>
      </div>
    </Popover>
  );
}
