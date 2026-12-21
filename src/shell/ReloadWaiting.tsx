// The title bar's steady "Press F10 in game to load the change" line: shown while a running game hasn't loaded
// changes made in gachamod (lib/reload.ts). Clicking it brings the game to the front and reloads; right-click for the
// reload settings.
// Owner: SYSTEM area.
import { Icon } from "../ui/Icon";
import { openMenu } from "../ui/ContextMenu";
import { autoReloadPref, reloadInGame, useReloadWaiting, waitingLine } from "../lib/reload";
import { reloadShortcutPref } from "../lib/prefs";
import { go, reloadKeyOf } from "../lib/store";
import { gameName } from "../lib/games";
import { t } from "../lib/i18n";
import type { GameState } from "../lib/api";

export function ReloadWaiting() {
  const games = useReloadWaiting();
  const g = games[0];
  return g ? <Chip game={g} /> : null;
}

function Chip({ game }: { game: GameState }) {
  const shortcut = reloadShortcutPref.use();
  const auto = autoReloadPref(game.id).use();
  const key = reloadKeyOf(game.id);
  const name = gameName(game);
  const how = auto ? t("gachamod presses {key} when you go back to the game.", { key }) : t("Press {key} in the game to load them.", { key });
  const now = shortcut ? t("Click to bring it to the front and reload now ({shortcut})", { shortcut }) : t("Click to bring it to the front and reload now");
  const menu = (at: { x: number; y: number } | Element) => openMenu(at, [
    { label: t("Reload now"), icon: "refresh", keys: shortcut || undefined, onClick: () => void reloadInGame(game) },
    { label: t("Reload settings"), icon: "settings", onClick: () => go({ view: "settings", section: "mods-reload" }) },
  ]);
  // one steady line until the game reloaded (gacha-core devtools watches its load count), never a toast per change
  return (
    <button type="button" className="tb-act" aria-live="polite" title={t("{game} hasn't loaded your changes yet. {how} {now}", { game: name, how, now })}
      onClick={() => void reloadInGame(game)} onContextMenu={(e) => { e.preventDefault(); e.stopPropagation(); menu({ x: e.clientX, y: e.clientY }); }}>
      <Icon name="refresh" />
      <span className="tb-act-t">{waitingLine(auto, key)}</span>
      {shortcut && (auto || shortcut.toLowerCase() !== key.toLowerCase()) && <span className="tb-act-s">{shortcut}</span>}
    </button>
  );
}
