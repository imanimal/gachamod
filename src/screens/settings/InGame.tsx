// Settings › In game: switching skins while you play (ingame/InGamePanel.tsx), the key list over the game
// (ingame/KeyListPanel.tsx), and reloading mods in the running game, all for the game picked in the sidebar. The reload
// settings are the same ones Settings' Mods and Hotkeys pages and Files and logs show (one store each, so every copy
// agrees). Owner: SETTINGS/AI area; INGAME owns its two panels.
import { Panel, Toggle } from "../../ui/kit";
import type { GameState } from "../../lib/api";
import { useGame } from "../../lib/store";
import { autoReloadPref, preloadSoonPref } from "../../lib/reload";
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
        <SetRow label={t("Reload mods after each change")}
          tip={t("Brings the game to the front and reloads the mods after every change you make in gachamod")}>
          <ReloadAfterChangeSwitch />
        </SetRow>
        <GoBackRow key={game.id} game={game} />
        <PreloadRow key={`p-${game.id}`} game={game} />
      </div>
      <div className="set-hotkeys">
        <HotkeyField label={t("Reload mods in game")} value={reload} bareF reloadKey="" reset="F10"
          onChange={(v) => void reloadShortcutPref.set(v, v ? t("Reload mods in game: {key}", { key: v }) : t("Reload mods in game has no key"))}
          hint={t("Works in gachamod's window: brings the running game to the front and reloads the mods. View + X does it on a controller")} />
      </div>
    </Panel>
  );
}

/** "Reload automatically" for one game: the same setting as its row on Settings' Mods page. */
function GoBackRow({ game }: { game: GameState }) {
  const auto = autoReloadPref(game.id);
  const on = auto.use();
  return (
    <SetRow label={t("Reload automatically")}
      tip={t("Changes you make in the menu over the game reload it by themselves when they need to. Changes made in gachamod wait until you press the game's reload key")}>
      <Toggle checked={on}
        onChange={(v) => void auto.set(v, v ? t("{game} reloads mods automatically", { game: gameShort(game) }) : t("You press {game}'s reload key yourself", { game: gameShort(game) }))} />
    </SetRow>
  );
}

/** "Load only skins you'll switch to soon" for one game: fewer mods loaded, so each reload is quicker. */
function PreloadRow({ game }: { game: GameState }) {
  const soon = preloadSoonPref(game.id);
  const on = soon.use();
  return (
    <SetRow label={t("Load only skins you'll switch to soon")}
      tip={t("Keeps loaded: skins on now, favourites, profile skins and characters you played lately. Other skins need one reload when you pick them. Reloads get faster")}>
      <Toggle checked={on}
        onChange={(v) => void soon.set(v, v ? t("{game} loads only skins you'll switch to soon", { game: gameShort(game) }) : t("{game} keeps every skin loaded", { game: gameShort(game) }))} />
    </SetRow>
  );
}
