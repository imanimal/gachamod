// Every change gachamod made to one mod's files (a fix, a key change, in-game switching, a split, an edit the AI
// helper picked), newest first, each with Undo, or Redo once undone. Each is a backup taken right before the change
// (crates/gacha-core/src/backups.rs), and toasts and Ctrl+Z don't last, so this stays folded in the mod's details
// for as long as the backups do. Owner: LIBRARY area.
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
const isRedo = (b: Backup) => b.label.startsWith(REDO_PREFIX);
const undoneLabel = (label: string) => { while (label.startsWith(REDO_PREFIX)) label = label.slice(REDO_PREFIX.length); return label; };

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

  // a redo copy is the Redo of the change it undid; one whose change is gone shows as a change of its own
  const changes = list.filter((r) => !isRedo(r) || !list.some((b) => !isRedo(b) && b.label === undoneLabel(r.label) && b.at <= r.at));
  if (!changes.length) return null;
  const redoOf = (b: Backup) => list.find((r) => r.label === REDO_PREFIX + b.label && r.at >= b.at);
  // the files installed now came with the last update: backups from before it are of the older version
  const updated = mod.installedAt || 0;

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
      <summary className="panel-h" title={t("Every change gachamod made to this mod's files, with a backup to undo it")}>
        <h2 className="panel-t"><Icon name="undo" /><span>{t("Changes")}</span><span className="panel-n">{changes.length}</span></h2>
        <Icon name="chevron" className="mod-fixes-chev" />
      </summary>
      <ul className="panel-b mod-fixes-list">
        {changes.map((b) => {
          const what = tb(b.label);
          const redo = b.undone ? redoOf(b) : undefined;
          const old = b.at < updated;
          return (
            <li key={b.id} className={b.undone || b.moved ? "is-undone" : undefined}>
              <span className="mod-fixes-t">{what}</span>
              {old && (
                <span className="hint" title={t("From before the mod was updated. Undo puts these old files over the new version")}>{t("Older version")}</span>
              )}
              {b.moved
                ? <span className="hint" title={t("The mod's files moved since (split, combined with other mods or a part turned off), so this backup no longer fits them")}>{t("Can't undo")}</span>
                : <span className="hint" title={new Date(b.at * 1000).toLocaleString()}>{b.undone ? t("Undone") : timeAgo(b.at)}</span>}
              {!b.undone && !b.moved && (
                <Button size="sm" icon="undo" busy={busy === b.id} disabled={!!busy} onClick={() => void put(b, t("Undid {change}", { change: what }))}
                  title={old ? t("Put the old files over the new version") : t("Put the files back as they were before this change")}>{t("Undo")}</Button>
              )}
              {redo && !redo.moved && (
                <Button size="sm" variant="ghost" icon="redo" busy={busy === redo.id} disabled={!!busy} onClick={() => void put(redo, t("Redid {change}", { change: what }))}
                  title={t("Make this change again")}>{t("Redo")}</Button>
              )}
            </li>
          );
        })}
      </ul>
    </details>
  );
}
