// The tick for another manager's launch arguments: they come along only when the player has read them and says so.
// Used by "Mods from other managers" (MovePanel.tsx) and the first start (first/First.tsx). Owner: MODTOOLS area.
import type { GameId } from "../../lib/api";
import { gameShort } from "../../lib/games";
import { t } from "../../lib/i18n";
import { oxford } from "../../lib/notes";
import { allGames } from "../../lib/store";
import { Checkbox } from "../../ui/kit";

export function ArgsTick({ found, on, onChange, disabled }: { found: Array<{ game: GameId; args?: string | null }>; on: boolean; onChange: (v: boolean) => void; disabled?: boolean }) {
  const list = found.filter((f) => f.args);
  if (!list.length) return null;
  const each = [...new Set(list.map((f) => t("{game} with {args}", { game: gameShort(allGames().find((g) => g.id === f.game)) || f.game, args: f.args! })))];
  return <Checkbox checked={on} onChange={onChange} disabled={disabled} label={t("Also start {list}", { list: oxford(each) })}
    title={t("Launch arguments from the other manager. They go in Settings › Launch options, where you can change them")} />;
}
