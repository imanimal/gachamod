// Settings › In game: switching skins while you play (ingame/InGamePanel.tsx), the key list over the game
// (ingame/KeyListPanel.tsx), and reloading mods in the running game, all for the game picked in the sidebar. The reload
// settings are the same ones Settings' Mods and Hotkeys pages and Files and logs show (one store each, so every copy
// agrees). Owner: SETTINGS/AI area; INGAME owns its two panels.
import { Panel, Toggle } from "../../ui/kit";
import type { GameState } from "../../lib/api";
import { useGame } from "../../lib/store";
import { autoReloadPref } from "../../lib/reload";
import { reloadShortcutPref } from "../../lib/prefs";
import { InGamePanel } from "../ingame/InGamePanel";
import { KeyListPanel } from "../ingame/KeyListPanel";
import { HotkeyField } from "../profiles/HotkeyField";
import { ReloadAfterChangeSwitch } from "./Sections";
import { SetRow } from "./parts";
import { t } from "../../lib/i18n";
import { gameShort } from "../../lib/games";

/** Switch skins in game, for the game picked in the sidebar. */
export function InGameSection() {
  const game = useGame();
  return game ? <InGamePanel key={game.id} game={game.id} /> : null;
}

/** Key list in game, for the game picked in the sidebar. */
export function KeyListSection() {
  const game = useGame();
  return game ? <KeyListPanel key={game.id} game={game.id} /> : null;
}

/** Reloading mods in the running game: after each change, when you go back to the game, and gachamod's key for it. */
export function ReloadSection() {
  const game = useGame();
  const reload = reloadShortcutPref.use();
  if (!game) return null;
  return (
    <Panel title={t("Reloading mods in game")} icon="refresh" id="reload">
      <div className="set-rows">
        <SetRow label={t("Reload the game after each change")}
          hint={t("Brings the running game to the front and presses {key} after every change you make in gachamod", { key: game.reloadKey || "F10" })}>
          <ReloadAfterChangeSwitch />
        </SetRow>
        <GoBackRow key={game.id} game={game} />
      </div>
      <div className="set-hotkeys">
        <HotkeyField label={t("Reload mods in game")} value={reload} bareF reloadKey="" reset="F10"
          onChange={(v) => void reloadShortcutPref.set(v, v ? t("Reload mods in game: {key}", { key: v }) : t("Reload mods in game has no key"))}
          hint={t("Works in gachamod's window: brings the running game to the front and presses the game's reload key. View + X does it on a controller")} />
      </div>
    </Panel>
  );
}

/** "Reload when you go back" for one game: the same setting as its row on Settings' Mods page. */
function GoBackRow({ game }: { game: GameState }) {
  const auto = autoReloadPref(game.id);
  const on = auto.use();
  return (
    <SetRow label={t("Reload when you go back")}
      hint={t("{game} only. When you switch back to it after a change, gachamod presses {key} there", { game: gameShort(game), key: game.reloadKey || "F10" })}>
      <Toggle checked={on}
        onChange={(v) => void auto.set(v, v ? t("{game} reloads when you go back to it", { game: gameShort(game) }) : t("You press {game}'s reload key yourself", { game: gameShort(game) }))} />
    </SetRow>
  );
}
