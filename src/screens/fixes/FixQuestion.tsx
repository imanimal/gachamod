// "Did the fix work in the game?", one line in a mod's details about the last fix made on it. Only once the game ran and closed since
// (gacha-core votes.rs `question`), so the player has seen it, and until it's answered or put away. Never a message or a dialog of its own.
// Owner: FIXES area.
import { useEffect, useRef, useState } from "react";
import { fixes, type GameId, type ModEntry } from "../../lib/api";
import { failedNow } from "../../lib/failedFixes";
import { t } from "../../lib/i18n";
import { onApp, useGames } from "../../lib/store";
import { IconButton, timeAgo } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { VoteButtons } from "./FixCard";
import { madeList, saidOf, whatWasDone, type Made } from "./made";
import { turnMade } from "./run";
import { sayVote } from "./votes";
import { WrongDialog } from "./WrongDialog";
import "../tools/tools.css";

export function FixQuestion({ game, mod }: { game: GameId; mod: ModEntry }) {
  const running = useGames().some((g) => g.id === game && g.running);
  const [m, setM] = useState<Made | null>(null);
  const [wrong, setWrong] = useState(false);
  const [tick, setTick] = useState(0);
  /** Answered here with a press, so the line stays to change it. */
  const answered = useRef(false);
  // undone, updated or turned off meanwhile
  useEffect(() => onApp((e) => { if (e.type === "library-refresh" && e.game === game) setTick((n) => n + 1); }), [game]);
  useEffect(() => {
    let live = true;
    fixes.question(game, mod.id).then((f) => { if (live) setM((was) => (f ? madeList([f], new Map([[mod.id, mod]]), new Map(), failedNow(game))[0]! : answered.current ? was : null)); }, () => {});
    return () => { live = false; };
  }, [game, mod, running, tick]);
  if (!m) return null;
  const say = (works: boolean | null) => { answered.current = true; setM({ ...m, vote: works, failed: undefined }); void sayVote(game, m, works).then((kept) => { if (!kept) setM(m); }); };
  // (in History the card shows it)
  const undo = async (x: Made) => { if (await turnMade(game, [x], [x])) toast(t("The files are as they were before the fix")); };
  return (
    <div className="row fx-made fx-asks" role="group" aria-label={t("Did the fix work in the game?")}>
      <span className="grow">{t("Did the fix work in the game?")}<span className="hint fx-made-note">{t("{what}, {when}", { what: whatWasDone(m), when: timeAgo(m.at) })}</span></span>
      <VoteButtons m={m} onWorks={() => say(saidOf(m) ? null : true)} onWrong={() => (saidOf(m) === false ? say(null) : (answered.current = false, setWrong(true)))} />
      <IconButton size="sm" icon="x" label={saidOf(m) === null ? t("Don't ask about this fix") : t("Close")} onClick={() => { setM(null); void fixes.closeQuestion(game, m.id).catch(() => {}); }} />
      {wrong && <WrongDialog game={game} m={m} onUndo={undo} onClose={() => { setWrong(false); setTick((n) => n + 1); }} />}
    </div>
  );
}
