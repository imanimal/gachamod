// The fixes gachamod applied to one mod (a hash fix, an ORFix call, a fixer run), each with Undo, or Redo once undone.
// A fix can break a mod, and its toast and Ctrl+Z don't last, so this stays folded under the mod's Problems in its
// details once a fix was applied. In-game switching and other edits gachamod makes for itself aren't listed. Each fix
// is a backup taken right before it (crates/gacha-core/src/backups.rs). Owner: LIBRARY area.
import { useCallback, useEffect, useRef, useState } from "react";
import { backups, errorText, type Backup, type ModEntry } from "../../lib/api";
import { record } from "../../lib/history";
import { t, tb } from "../../lib/i18n";
import { emitApp, onApp } from "../../lib/store";
import { Button, timeAgo } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { toast } from "../../ui/toast";

/** Restoring a backup first backs up what is there, labelled this way: restoring that one is the redo. */
const REDO_PREFIX = "Before undoing: ";

/** `tick` reads the list again (a fix just applied); `onChanged` runs after an Undo or Redo here. */
export function ModChanges({ mod, tick, onChanged }: { mod: ModEntry; tick?: number; onChanged?: () => void }) {
  const game = mod.game;
  const [list, setList] = useState<Backup[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const ask = useRef(0);
  const load = useCallback(() => {
    const n = ++ask.current;
    backups.list(game, mod.id).then((l) => { if (n === ask.current) setList(l); }, () => { if (n === ask.current) setList([]); });
  }, [game, mod.id]);
  // a new library copy of the mod (a fix, an undo from a toast) or a refresh of the game reads them again
  useEffect(() => { load(); }, [load, mod, tick]);
  useEffect(() => onApp((e) => { if (e.type === "library-refresh" && e.game === game) load(); }), [game, load]);

  // fixes to the files installed now: an update's new files start with none
  const fixes = list.filter((b) => b.fix && b.at >= (mod.installedAt || 0));
  if (!fixes.length) return null;
  const redoOf = (b: Backup) => list.find((r) => r.label === REDO_PREFIX + b.label && r.at >= b.at);

  const put = async (b: Backup, label: string) => {
    setBusy(b.id);
    try {
      let back = await backups.restore(b.id);
      emitApp({ type: "library-refresh", game });
      onChanged?.();
      const flip = async () => { back = await backups.restore(back.id); emitApp({ type: "library-refresh", game }); onChanged?.(); };
      // the row shows the new state, so Ctrl+Z works without a toast
      record({ label, undo: flip, redo: flip }, true);
    } catch (e) { toast(errorText(e), true); } finally { setBusy(null); load(); }
  };

  return (
    <details className="panel mi-panel mod-fixes">
      <summary className="panel-h" title={t("Fixes gachamod applied to this mod. If the mod looks wrong after one, undo it here")}>
        <h2 className="panel-t"><Icon name="undo" /><span>{t("Applied fixes")}</span><span className="panel-n">{fixes.length}</span></h2>
        <Icon name="chevron" className="mod-fixes-chev" />
      </summary>
      <ul className="panel-b mod-fixes-list">
        {fixes.map((b) => {
          const what = tb(b.label);
          const redo = b.undone ? redoOf(b) : undefined;
          return (
            <li key={b.id} className={b.undone ? "is-undone" : undefined}>
              <span className="mod-fixes-t">{what}</span>
              <span className="hint" title={new Date(b.at * 1000).toLocaleString()}>{b.undone ? t("Undone") : timeAgo(b.at)}</span>
              {!b.undone && (
                <Button size="sm" icon="undo" busy={busy === b.id} disabled={!!busy} onClick={() => void put(b, t("Undid {change}", { change: what }))}
                  title={t("Put the files back as they were before this fix")}>{t("Undo")}</Button>
              )}
              {redo && (
                <Button size="sm" variant="ghost" icon="redo" busy={busy === redo.id} disabled={!!busy} onClick={() => void put(redo, t("Redid {change}", { change: what }))}
                  title={t("Apply this fix again")}>{t("Redo")}</Button>
              )}
            </li>
          );
        })}
      </ul>
    </details>
  );
}
