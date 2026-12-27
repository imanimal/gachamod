// The quiet place under the run button, in the sidebar and on Home: one line about the game with what can be done about it. It takes the place
// of messages while a game starts or runs. Owner: HOME/PROFILES area.
import { Button } from "../../ui/kit";
import type { GameState } from "../../lib/api";
import { restartAsAdmin } from "../../lib/elevation";
import { gameMeta, gameName } from "../../lib/games";
import { placeFor } from "../../lib/places";
import { runningOf } from "../../lib/running";
import { go } from "../../lib/store";
import { english, t, tb } from "../../lib/i18n";
import { openExternal } from "../browse/actions";
import type { ToastAction } from "../../ui/toast";
import { restartWithMods } from "./PlayButton";

/** `note`: what the backend said about the start that is under way. `setUp`: Play starts without mods, and this sets them up. */
export function RunLine({ game, running, note, setUp }: { game: GameState; running: boolean; note: string | null; setUp?: () => void }) {
  if (note) return <Line text={tb(note)} act={actOf(game, english(note)) ?? placeFor(note)} />;
  if (setUp) return <Line act={{ label: t("Set up mods"), run: setUp }} />;
  const now = running ? runningOf(game) : null;
  if (!now) return null;
  if (now.without) return <Line warn text={t("Running without mods")} act={now.without === "old" ? undefined : { label: t("Restart with mods"), run: () => restartWithMods(game.id) }} />;
  // the menu is there once the mods are
  if (!now.modsIn || !now.menuKey) return null;
  if (now.menuBlocked) return <Line text={t("{key} can't open here, because {game} runs as administrator", { key: now.menuKey, game: gameName(game) })} act={{ label: t("Restart as administrator"), run: restartAsAdmin }} />;
  if (!now.menuKnown) {
    return <button type="button" className="run-line run-line-b" title={t("Opens Settings, In game")} onClick={() => go({ view: "settings", section: "ingame" })}>{t("{key} in the game: change skins", { key: now.menuKey })}</button>;
  }
  return null;
}

function actOf(game: GameState, en: string): ToastAction | undefined {
  if (/When gachamod runs as administrator, it does that for you/.test(en)) return { label: t("Restart as administrator"), run: restartAsAdmin };
  const loader = gameMeta(game.id).loader;
  if (/started from Aurora Launcher/.test(en) && loader) return { label: loader.label, run: () => openExternal(loader.url) };
  return undefined;
}

const Line = ({ text, act, warn }: { text?: string; act?: ToastAction; warn?: boolean }) => (
  <div className={`run-line${warn ? " is-warn" : ""}`} role="status">
    {text && <span>{text}</span>}
    {act && <Button size="sm" onClick={act.run}>{act.label}</Button>}
  </div>
);
