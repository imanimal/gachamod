// The line under a game in Settings, Games about the loader for mods with a program or a Lua script (gacha-core paks/code.rs): set it up when
// one waits for it, or take it out. Nothing for a game without such mods. Owner: SETTINGS area.
import { useEffect, useState } from "react";
import { Button } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { codeMods, errorText, type CodeState, type GameState } from "../../lib/api";
import { t } from "../../lib/i18n";
import { showCodeAsk } from "../library/codeAskOpen";

export function ProgramLoader({ game }: { game: GameState }) {
  const [now, setNow] = useState<CodeState | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    const look = () => void codeMods.state(game.id).then(setNow, () => {});
    look();
    const off = codeMods.onLook((p) => { if (p.game === game.id) look(); });
    return () => { void off.then((f) => f()); };
  }, [game.id]);
  if (!now || !(now.yes || now.waiting.length)) return null;
  const remove = () => { setBusy(true); void codeMods.set(game.id, false).then(() => codeMods.state(game.id)).then(setNow, (e) => toast(errorText(e), true)).finally(() => setBusy(false)); };
  return (
    <span className="row">
      {now.yes
        ? <Button size="sm" variant="ghost" icon="trash" busy={busy} disabled={game.running} title={game.running ? t("Close the game first") : t("Mods with a program or a Lua script then stay out of the game. They stay in gachamod")} onClick={remove}>{t("Remove the loader for programs")}</Button>
        : <Button size="sm" variant="primary" icon="install" onClick={() => showCodeAsk(game.id)}>{t("Set up the loader for programs")}</Button>}
    </span>
  );
}
