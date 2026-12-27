// The Testing the in-game menu panel: the Tester options switch and the row that opens the test. A testing tool (lib/testing.ts), in a file of
// its own so a release has none of it: Feedback.tsx is loaded whole. Owner: SETTINGS/AI area.
import { Button, Panel, Toggle } from "../../ui/kit";
import { SetRow } from "./parts";
import type { GameState } from "../../lib/api";
import { openGameCheck } from "../../lib/feedback";
import { gameShort } from "../../lib/games";
import { t } from "../../lib/i18n";
import { useGame } from "../../lib/store";
import { setTester, useMenuTestShown, useTester } from "../ingame/data";

/** Testing the in-game menu: the tester options and, while they're on, the test for the game picked in the sidebar when
 *  its menu isn't confirmed yet. On Feedback and privacy with the ids (the backend's "Turn on Tester options in
 *  Settings, Feedback and privacy" leads there) and on In game as a `copy` without them. Both share one state. */
export function TesterSection({ copy }: { copy?: boolean }) {
  const game = useGame();
  return (
    <Panel title={t("Testing the in-game menu")} icon="check" id={copy ? undefined : "tester"}>
      <div className="set-rows">
        <TesterRow id={copy ? undefined : "set-tester"} />
        {game && <MenuTestRow key={game.id} game={game} id={copy ? undefined : "set-gamecheck"} />}
      </div>
    </Panel>
  );
}

/** Shows only with tester options on, in a game whose in-game menu isn't confirmed. */
function MenuTestRow({ game, id }: { game: GameState; id?: string }) {
  const shown = useMenuTestShown(game.id);
  if (!shown) return null;
  const name = gameShort(game);
  return (
    <SetRow id={id} label={t("Test the in-game menu")}
      tip={t("I can't test every game myself. This walks you through trying the in-game menu in {game}, one step at a time, then sends me what worked and what didn't. About ten minutes with the game open", { game: name })}>
      <Button size="sm" icon="check" onClick={openGameCheck} data-t="gamecheck-open" title={t("Opens the test for {game}, the game picked in the sidebar", { game: name })}>{t("Start test")}</Button>
    </SetRow>
  );
}

/** Tester options: the menu the game draws, in the games that don't have it already (live.rs drawn_menu_open), and the
 *  test that sends me how it went there. Switching in game with the menu over the game works in every game without
 *  them. */
function TesterRow({ id }: { id?: string }) {
  const on = useTester();
  return (
    <SetRow id={id} label={t("Tester options")}
      tip={t("Adds the skin menu the game draws itself to Wuthering Waves, Endfield, and the other games, and a test that sends me how it went. Zenless Zone Zero, Genshin Impact, Star Rail, and Honkai Impact 3rd always have it. Unlike gachamod's menu over the game, it opens in exclusive fullscreen")}>
      <Toggle checked={on} onChange={(v) => void setTester(v)} />
    </SetRow>
  );
}
