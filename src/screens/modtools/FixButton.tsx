// The button that makes one fix from modtools.lint, in a card's details in Mods > Problems and in a mod's drawer. A fix
// nobody checked on a real mod is a quieter button with a line under it that says so. Owner: MODTOOLS area.
import type { FixVotes, GameId, ModProblems, ProblemFix } from "../../lib/api";
import { Button } from "../../ui/kit";
import { possibleFixNote } from "../../lib/fixes";
import { isPossibleFix } from "./fixKinds";
import { applyFix, fixHint, fixIcon, fixLabel } from "./problems";

/** One fix. Which of several files stays on is chosen in rows of their own (PickRows.tsx). */
export function FixButton({ game, m, fix, votes, busyKey, busy, run, onDone }: {
  game: GameId; m: ModProblems; fix: ProblemFix; votes?: FixVotes | null; busyKey: string; busy: string | null;
  run: (key: string, job: () => Promise<unknown>) => Promise<void>; onDone?: () => void;
}) {
  // a fix that failed may have found the mod already changed, so the list reloads either way
  const make = (f: ProblemFix) => void run(busyKey, async () => { await applyFix(game, m, f); onDone?.(); });
  const possible = isPossibleFix(fix) || !!votes?.fails;
  return (
    <span className={possible ? "tp-fix tp-fix-possible" : "tp-fix row"}>
      <Button size="sm" variant={possible ? "secondary" : fix.kind === "find" || fix.kind === "page" ? undefined : "primary"} icon={fixIcon(game, fix, m)} busy={busy === busyKey} disabled={!!busy} title={fixHint(game, fix, m)} onClick={() => make(fix)}>{fixLabel(game, fix, m)}</Button>
      {possible && <span className="hint fx-possible">{possibleFixNote(votes)}</span>}
    </span>
  );
}
