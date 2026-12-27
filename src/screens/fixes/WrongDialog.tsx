// "Doesn't work" on a fix in History or in a mod's details: undo it, remember it for this mod (lib/failedFixes.ts), count it with the other
// players' answers (votes.ts), and tell the developer if the player ticks that. What would be sent stands there word for word, and nothing goes without the press. Owner: FIXES area.
import { useEffect, useState } from "react";
import { errorText, fixes, report, type GameId } from "../../lib/api";
import { setFailed } from "../../lib/failedFixes";
import { modMark } from "../../lib/holds";
import { t } from "../../lib/i18n";
import { Button, Checkbox, Dialog, TextField } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { canUndo, fixKey, whatWasDone, type Made } from "./made";
import { sayVote } from "./votes";

export function WrongDialog({ game, m, onUndo, onClose }: { game: GameId; m: Made; onUndo: (m: Made) => Promise<unknown>; onClose: () => void }) {
  const can = canUndo(m);
  const [undo, setUndo] = useState(can);
  const [send, setSend] = useState(false);
  const [words, setWords] = useState("");
  const [facts, setFacts] = useState<Record<string, unknown> | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!send || facts) return;
    let live = true;
    fixes.facts(game, m.id).then((f) => { if (live) setFacts(f); }, (e) => { if (live) { toast(errorText(e), true); setSend(false); } });
    return () => { live = false; };
  }, [send, facts, game, m.id]);
  const done = async () => {
    setBusy(true);
    let sent = false;
    // sent first: the hashes the fix put in are still in the files
    if (send) {
      try { await report.feedback({ kind: "problem", text: words.trim(), logs: false, game, fix: m.id }); sent = true; }
      catch (e) { toast(errorText(e), true); setBusy(false); return; }
    }
    try {
      await setFailed(game, m.id, { modId: m.modId, fix: fixKey(m) ?? "", mark: m.mod ? modMark(m.mod) : "", ...(sent ? { sent } : {}) });
      await sayVote(game, m, false);
      if (undo) await onUndo(m);
      if (sent) toast(t("Thanks. I got what you sent"));
      onClose();
    } catch (e) { toast(errorText(e), true); setBusy(false); }
  };
  return (
    <Dialog title={t("This fix doesn't work?")} icon="flag" onClose={onClose} locked={busy ? t("Still working on it") : undefined} footer={<>
      <Button variant="ghost" onClick={onClose} disabled={busy}>{t("Cancel")}</Button>
      <Button variant="primary" busy={busy} disabled={send && !facts} onClick={() => void done()}>{undo && send ? t("Undo and send") : undo ? t("Undo it") : send ? t("Send") : t("Remember it")}</Button>
    </>}>
      <div className="fix-wrong">
        <p>{t("{mod}: {what}", { mod: m.name, what: whatWasDone(m) })}</p>
        <p className="hint">{t("gachamod won't offer this fix for this mod as a checked one again, until the mod gets an update.")} {m.fix && t("Other players see how many said it doesn't work. No names are sent.")}</p>
        {can && <Checkbox checked={undo} disabled={busy} onChange={setUndo} label={t("Put the old files back")} />}
        <Checkbox checked={send} disabled={busy} onChange={setSend} label={t("Tell me about it, so I can repair the fix")} />
        {send && <>
          <TextField multiline rows={3} label={t("What's wrong in game? (optional)")} value={words} onChange={setWords} disabled={busy} placeholder={t("For example: the hair is black, or the mod doesn't show")} />
          <details className="feedback-more" open>
            <summary>{t("What gets sent")}</summary>
            <p className="hint">{t("Only this, your words, and the versions of gachamod and Windows. No files, folders or names of your PC.")}</p>
            <pre className="mono">{facts ? JSON.stringify(facts, null, 1) : t("Reading the hashes")}</pre>
          </details>
        </>}
      </div>
    </Dialog>
  );
}
