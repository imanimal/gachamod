// The button that makes one fix from modtools.lint, in a card's details in Mods > Problems and in a mod's drawer. A fix
// nobody checked on a real mod is a quieter button with a line under it that says so. Owner: MODTOOLS area.
import type { FixVotes, GameId, ModProblems, ProblemFix } from "../../lib/api";
import { Button } from "../../ui/kit";
import { possibleFixNote } from "../../lib/fixes";
import { t } from "../../lib/i18n";
import { isPossibleFix } from "./fixKinds";
import { applyFix, fixHint, fixIcon, fixLabel, leadsNowhere } from "./problems";
import { KeyChip } from "../../ui/KeyEditor";

/** The key a "key" fix changes: a click on it and the next press is the new one, whatever gachamod would have picked. */
export function KeyPick({ game, m, fix, busyKey, busy, run, onDone }: {
  game: GameId; m: ModProblems; fix: ProblemFix; busyKey: string; busy: string | null;
  run: (key: string, job: () => Promise<unknown>) => Promise<void>; onDone?: () => void;
}) {
  return (
    <span className="tp-key">
      <span className="hint">{fix.to ? t("Or press your own key") : t("Click, then press the new key")}</span>
      <KeyChip line={{ label: fix.from ?? "", field: "key", original: null, originalLabel: null, off: false }} disabled={!!busy}
        onBinding={(to) => void run(busyKey, async () => { await applyFix(game, m, { ...fix, to }); onDone?.(); })} />
    </span>
  );
}

/** One fix. Which of several files stays on is chosen in rows of their own (PickRows.tsx). */
export function FixButton({ game, m, fix, votes, busyKey, busy, run, onDone }: {
  game: GameId; m: ModProblems; fix: ProblemFix; votes?: FixVotes | null; busyKey: string; busy: string | null;
  run: (key: string, job: () => Promise<unknown>) => Promise<void>; onDone?: () => void;
}) {
  // a fix that failed may have found the mod already changed, so the list reloads either way
  const make = (f: ProblemFix) => void run(busyKey, async () => { await applyFix(game, m, f); onDone?.(); });
  const possible = isPossibleFix(fix) || !!votes?.fails;
  if (leadsNowhere(game, fix, m)) return null;
  const pick = fix.kind === "key" && <KeyPick game={game} m={m} fix={fix} busyKey={busyKey} busy={busy} run={run} onDone={onDone} />;
  if (pick && !fix.to) return <span className="tp-fix row">{pick}</span>;
  return (
    <span className={possible ? "tp-fix tp-fix-possible" : "tp-fix row"}>
      <Button size="sm" variant={possible ? "secondary" : fix.kind === "find" || fix.kind === "page" ? undefined : "primary"} icon={fixIcon(game, fix)} busy={busy === busyKey} disabled={!!busy} title={fixHint(game, fix)} onClick={() => make(fix)}>{fixLabel(game, fix)}</Button>
      {pick}
      {possible && <span className="hint fx-possible">{possibleFixNote(votes)}</span>}
    </span>
  );
}
