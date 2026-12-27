// A mod can look wrong in the game though no check finds anything. What helps then stands under "No problems found." in Mods >
// Problems, and as one quiet line under a list: a look for updates, and the game's own fixer on one mod. The window that asks
// which mod doesn't show (shell/NotShowing.tsx) comes first. Owner: FIXES area.
import { useMemo, useState } from "react";
import type { GameId, ModEntry } from "../../lib/api";
import { fixerName, useGameFixer } from "../../lib/fixes";
import { t } from "../../lib/i18n";
import { openNotShowing } from "../../shell/state";
import { Button, Dialog } from "../../ui/kit";
import { checkForUpdates, runGameFixer } from "../library/actions";
import { useCheckingUpdates } from "../library/data";
import { ModPickList } from "../library/ModPickList";

/** `menu`: in the menu over the running game, where the window that asks which mod doesn't show isn't (its answers restart the game). */
export function StillWrong({ game, mods, quiet, menu }: { game: GameId; mods: ModEntry[]; quiet?: boolean; menu?: boolean }) {
  const fixer = useGameFixer(game), checking = useCheckingUpdates(game);
  const [picking, setPicking] = useState(false);
  // the ones the game shows now come first
  const list = useMemo(() => mods.filter((m) => m.iniCount > 0).sort((a, b) => Number(b.enabled) - Number(a.enabled) || a.name.localeCompare(b.name)), [mods]);
  const tool = fixer ? fixerName(fixer.name) : "";
  const ways = <>
    {!menu && <Button size={quiet ? "sm" : "md"} variant={quiet ? "ghost" : "secondary"} icon="hide" onClick={() => openNotShowing()}>{t("A mod doesn't show")}</Button>}
    {mods.some((m) => m.source) && <Button size={quiet ? "sm" : "md"} variant={quiet ? "ghost" : "secondary"} icon="update" busy={checking} title={t("Asks GameBanana for newer versions of your mods, which often repair them")} onClick={() => void checkForUpdates(game, mods)}>{t("Check for updates")}</Button>}
    {fixer && list.length > 0 && <Button size={quiet ? "sm" : "md"} variant={quiet ? "ghost" : "secondary"} icon="wand" title={t("Runs {tool} on the mod you pick. gachamod keeps a copy first, and Undo puts it back", { tool })} onClick={() => setPicking(true)}>{t("Pick a mod")}</Button>}
  </>;
  if (!mods.length || (menu && !mods.some((m) => m.source) && !(fixer && list.length))) return null;
  return (
    <div className={`fix-still${quiet ? " is-quiet" : ""}`}>
      <span className={quiet ? "hint" : undefined}>{t("Does a mod still look wrong in the game?")}</span>
      <span className="row fix-wrap">{ways}</span>
      {picking && fixer && (
        <Dialog title={t("Which mod looks wrong?")} icon="wand" size="md" className="submod-dialog" onClose={() => setPicking(false)}
          footer={<><span className="grow" /><Button variant="ghost" onClick={() => setPicking(false)}>{t("Cancel")}</Button></>}>
          <p className="hint submod-intro">{t("Runs {tool} on the mod you pick. gachamod keeps a copy first, and Undo puts it back", { tool })}</p>
          <ModPickList mods={list} none={t("No mods to pick")} onPick={(m) => { setPicking(false); void runGameFixer(game, m, fixer); }} />
        </Dialog>
      )}
    </div>
  );
}
