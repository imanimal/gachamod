// Old copies of inis (a fixer's BACKUP_ files, Explorer's "x - Copy.ini") that the game reads beside the real ones: one line
// over the Problems list for all mods, one button, and Undo in the same place once they are off. The check and the
// renaming are in crates/gacha-core/src/ini/copies.rs. Owner: FIXES area.
import { useState } from "react";
import type { GameId, ModProblems } from "../../lib/api";
import { undo, useHistory } from "../../lib/history";
import { t, tn } from "../../lib/i18n";
import { Badge, Button } from "../../ui/kit";
import { showsSeverity, type ProblemFilter } from "./problemFilter";
import { copiesTurnedOff, turnOffCopies } from "./problems";

/** `mods`: the ones with copies, each with only that problem. */
export function OldCopies({ game, mods, filter, busy, run }: {
  game: GameId; mods: ModProblems[]; filter: ProblemFilter; busy: string | null; run: (key: string, job: () => Promise<unknown>) => Promise<void>;
}) {
  useHistory();
  const [step, setStep] = useState<number | null>(null);
  const done = filter.state !== "open" && showsSeverity(filter, "warn") ? copiesTurnedOff(game) : null;
  if (!mods.length && !done) return null;
  const files = mods.reduce((s, m) => s + m.problems.reduce((n, p) => n + (p.fix?.inis.length ?? 0), 0), 0);
  return (
    <ul className="tp-list tp-problem-list tp-copies">
      {mods.length > 0 ? (
        <li className="tp-problem tp-problem-item row">
          <Badge tone="warn">{t("Warning")}</Badge>
          <span className="grow tp-problem-t">
            {tn(mods.length, "{n} mod has old copies of .ini files that the game loads too, so the mod gets drawn twice or the keys clash.",
              "{n} mods have old copies of .ini files that the game loads too, so they get drawn twice or their keys clash.")}
          </span>
          <Button size="sm" variant="primary" icon="wand" busy={busy === "copies"} progress={step} disabled={!!busy}
            title={t("Puts DISABLED_ in front of the copies, so the game skips them. No file is deleted. Undo brings the old names back")}
            onClick={() => void run("copies", async () => {
              try { await turnOffCopies(game, mods, (n, of) => setStep(n / of)); } finally { setStep(null); }
            })}>{tn(files, "Turn off {n} copy", "Turn off {n} copies")}</Button>
        </li>
      ) : done && (
        <li className="tp-problem tp-problem-item row fx-made">
          <Badge tone="ok" icon="check">{t("Fixed")}</Badge>
          <span className="grow tp-problem-t">{done.label}</span>
          <Button size="sm" variant="ghost" icon="undo" busy={busy === "copies-undo"} disabled={!!busy} title={t("Bring the old file names back")}
            onClick={() => void run("copies-undo", () => undo(done.entry))}>{t("Undo")}</Button>
        </li>
      )}
    </ul>
  );
}
