// The title bar's steady "Press F10 in the game" line: shown while a running game hasn't loaded
// changes made in gachamod (lib/reload.ts). For one the player asked to see in the game it says that it loads by itself. Clicking it brings the game to the front and reloads; right-click for the
// reload settings.
// Owner: SYSTEM area.
import { Icon } from "../ui/Icon";
import { openMenu } from "../ui/ContextMenu";
import { reloadInGame, useReloadWaiting, waitingLine } from "../lib/reload";
import { useModsReload } from "../screens/ingame/reloadLine";
import { reloadShortcutPref } from "../lib/prefs";
import { go, reloadKeyOf } from "../lib/store";
import { gameName, loadsItself } from "../lib/games";
import { t } from "../lib/i18n";
import type { GameState } from "../lib/api";

export function ReloadWaiting() {
  const games = useReloadWaiting();
  const g = games[0];
  if (loadsItself(g)) return <span className="tb-act" aria-live="polite" title={t("{game} reads mods when it starts. Close it and press Play to see your changes", { game: gameName(g!) })}><Icon name="refresh" /><span className="tb-act-t">{t("Shows at the next start")}</span></span>;
  return g ? <Chip game={g} /> : null;
}

function Chip({ game }: { game: GameState }) {
  const shortcut = reloadShortcutPref.use();
  const phase = useModsReload(game.id)?.phase;
  const auto = phase === "later" || phase === "soon";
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
    <button type="button" className="tb-act" aria-live="polite" aria-label={waitingLine(auto, key)} title={t("{game} hasn't loaded your changes yet. {how} {now}", { game: name, how, now })}
      onClick={() => void reloadInGame(game)} onContextMenu={(e) => { e.preventDefault(); e.stopPropagation(); menu({ x: e.clientX, y: e.clientY }); }}>
      <Icon name="refresh" />
      <span className="tb-act-t">{waitingLine(auto, key)}</span>
      {shortcut && (auto || shortcut.toLowerCase() !== key.toLowerCase()) && <span className="tb-act-s">{shortcut}</span>}
    </button>
  );
}
