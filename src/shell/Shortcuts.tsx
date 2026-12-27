// The lists of keys, drawn from lib/keys.ts by the shortcuts sheet (? in App.tsx), Settings > Hotkeys and Settings >
// In game, so they always agree. Owner: SHELL area.
import type { GameId } from "../lib/api";
import { t } from "../lib/i18n";
import { MOD_SHORTCUTS, OVERLAY_SHORTCUTS, PAD_SHORTCUTS, gameShortcuts, shortcutsNow, type Keys } from "../lib/keys";
import { go, reloadKeyOf, useGame } from "../lib/store";
import { loadsItself } from "../lib/games";
import { useTesting } from "../lib/testing";
import { Button, Waiting } from "../ui/kit";
import { PadKeys } from "../ui/Pad";
import { useLive } from "../screens/ingame/data";
import { useKeyList } from "../screens/ingame/KeyListParts";
import { setHelpOpen } from "./state";

/** Keys, or a controller's buttons, and what they do, one per line. */
export function KeyRows({ rows }: { rows: ReadonlyArray<readonly [Keys, string]> }) {
  return <div className="keys-list">{rows.map(([k, what], i) => <div key={i}>{typeof k === "string" ? <kbd>{k}</kbd> : <PadKeys keys={k} />}<span>{what}</span></div>)}</div>;
}

/** The app's keys, the keys on a mod and the controller's buttons. `game`: also the keys while that game runs. */
export function ShortcutGroups({ game }: { game?: GameId | null }) {
  useTesting();
  // a game that loads its mods itself has nothing to reload
  const still = loadsItself(useGame()), rows = <K extends Keys>(all: ReadonlyArray<readonly [K, string]>) => (still ? all.filter(([, what]) => what !== t("Reload mods in the running game")) : all);
  return (
    <>
      <KeyRows rows={rows(shortcutsNow())} />
      <h3 className="sub-h">{t("On a mod")}</h3>
      <KeyRows rows={MOD_SHORTCUTS} />
      <h3 className="sub-h">{t("Controller")}</h3>
      <KeyRows rows={rows(PAD_SHORTCUTS)} />
      {game && <InGame game={game} />}
    </>
  );
}

/** The keys while the game runs, as this game has them, with the way to change them. */
function InGame({ game }: { game: GameId }) {
  const info = useLive(game);
  const { list, error, reload } = useKeyList(game);
  const open = () => { setHelpOpen(false); go({ view: "settings", section: "menu-keys" }); };
  return (
    <>
      <h3 className="sub-h">{t("In game")}</h3>
      {!list && error ? <p className="hint row"><span>{t("Couldn't read the key list: {error}", { error })}</span><Button size="sm" icon="refresh" onClick={() => reload()}>{t("Try again")}</Button></p>
        : !info || !list ? <Waiting what={t("Reading the game's keys")} />
        : <KeyRows rows={gameShortcuts({ menu: info.all ? info.menu.key : undefined, list: list.settings.on && list.available ? list.settings.key : undefined, reload: loadsItself(game) ? undefined : reloadKeyOf(game) })} />}
      {info?.all && (
        <>
          <h3 className="sub-h">{t("In the menu over the game")}</h3>
          <KeyRows rows={OVERLAY_SHORTCUTS} />
        </>
      )}
      <p className="hint row">
        <Button size="sm" variant="ghost" icon="keyboard" onClick={open} title={t("Change the in-game keys")}>{t("Hotkey settings")}</Button></p>
    </>
  );
}
