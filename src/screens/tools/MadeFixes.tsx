// Fixes just made on one mod, each with its Undo, shown in the mod's details where the fix button was once the problem it
// fixed is gone. A possible fix (one nobody checked) says so, since its result is what the player has to look at in game.
// lib/fixes.ts noteFix records them. Every fix, also from before, is in History in Mods > Problems. Owner: FIXES area.
import { useState } from "react";
import type { GameId } from "../../lib/api";
import { healthNow, madeFixesNow, useMadeFixes, type MadeFix } from "../../lib/fixes";
import { undo } from "../../lib/history";
import { t } from "../../lib/i18n";
import { Badge, Button } from "../../ui/kit";
import { FixerCredit } from "./FixerCredit";
import { FixCredits } from "./FixCredits";
import "../modtools/modtools.css";
import "./tools.css";

/** One line per fix made on the mod that can still be undone. */
export function MadeFixes({ game, modId }: { game: GameId; modId: string }) {
  useMadeFixes();
  const [busy, setBusy] = useState<number | null>(null);
  const list = madeFixesNow(game, modId);
  const back = async (f: MadeFix) => {
    setBusy(f.entry.id);
    try { await undo(f.entry); } finally { setBusy(null); }
  };
  return (<>
    {list.map((f) => (
      <span key={f.key} className="row fx-made">
        <Badge tone={f.possible ? "info" : "ok"} icon="check"
          title={f.possible ? t("A possible fix was made. Nobody has checked it on a mod like this one, so look at the mod in game") : t("Fixed. Undo puts the files back")}>
          {f.possible ? t("Tried a fix") : t("Fixed")}
        </Badge>
        <span className="grow fx-made-t">
          {f.label}
          {f.key === "health" && <FixCredits credits={healthNow(game).get(modId)?.credits} />}
          {f.possible && <span className="hint fx-made-note">{t("If the mod looks wrong in game, Undo puts the files back as they were")}</span>}
          {f.tool && <FixerCredit tool={f.tool} />}
        </span>
        <Button size="sm" variant={f.possible ? "secondary" : "ghost"} icon="undo" busy={busy === f.entry.id} disabled={busy !== null}
          title={f.of ? t("Made with {n} fixes in one step. Undo puts all of them back", { n: f.of }) : t("Put the mod's files back as they were before this fix")} onClick={() => void back(f)}>{t("Undo")}</Button>
      </span>
    ))}
  </>);
}
