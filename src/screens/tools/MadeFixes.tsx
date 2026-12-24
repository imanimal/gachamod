// Fixes just made on one mod, each with its Undo, shown where the fix button was once the problem it fixed is gone:
// a row under Fixes and Problems in Mods' Problems tab, and a mod's details. A possible fix (one nobody checked) says
// so, since its result is what the player has to look at in game. lib/fixes.ts noteFix records them. Owner: FIXES area.
import { useState } from "react";
import type { GameId } from "../../lib/api";
import { madeFixesNow, useMadeFixes, type MadeFix } from "../../lib/fixes";
import { undo } from "../../lib/history";
import { t } from "../../lib/i18n";
import { Badge, Button } from "../../ui/kit";
import "../modtools/modtools.css";
import "./tools.css";

/** One line per fix made on the mod that can still be undone. `as`: the element each line is, for the list it sits in.
 *  `only` keeps the fixes of one place (the Problems list shows lint fixes, the Fixes list the game update ones). */
export function MadeFixes({ game, modId, only, as = "li" }: {
  game: GameId; modId: string; only?: (f: MadeFix) => boolean; as?: "li" | "span";
}) {
  useMadeFixes();
  const [busy, setBusy] = useState<number | null>(null);
  const list = madeFixesNow(game, modId).filter((f) => !only || only(f));
  if (!list.length) return null;
  const Line = as;
  const back = async (f: MadeFix) => {
    setBusy(f.entry.id);
    try { await undo(f.entry); } finally { setBusy(null); }
  };
  return (<>
    {list.map((f) => (
      <Line key={f.key} className="tp-problem-item row fx-made">
        <Badge tone={f.possible ? "info" : "ok"} icon="check"
          title={f.possible ? t("A possible fix was made. Nobody has checked it on a mod like this one, so look at the mod in game") : t("Fixed. Undo puts the files back")}>
          {f.possible ? t("Possible fix made") : t("Fixed")}
        </Badge>
        <span className="grow tp-problem-t">
          {f.label}
          {f.possible && <span className="hint fx-made-note">{t("If the mod looks wrong in game, Undo puts the files back as they were")}</span>}
        </span>
        <Button size="sm" variant={f.possible ? "secondary" : "ghost"} icon="undo" busy={busy === f.entry.id} disabled={busy !== null}
          title={f.of ? t("Fix all made {n} fixes as one step. Undo puts all of them back", { n: f.of }) : t("Put the mod's files back as they were before this fix")} onClick={() => void back(f)}>{t("Undo")}</Button>
      </Line>
    ))}
  </>);
}
