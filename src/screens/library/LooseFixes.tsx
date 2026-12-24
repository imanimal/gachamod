// Fixes that were installed as mods of their own before gachamod could tell (a new face for one outfit): a row on the Mods
// page and in Problems offers to put each into the mod it is for, with the list to look at first. One Undo takes them out
// again, and the answer is remembered (install/addon.rs `loose_fixes`). Owner: ONLINE area.
import { useEffect, useState, useSyncExternalStore } from "react";
import { backups, errorText, installs, library, settings, type GameId, type LooseFix, type ModStates } from "../../lib/api";
import { record } from "../../lib/history";
import { t, tn } from "../../lib/i18n";
import { notesText } from "../../lib/notes";
import { emitApp } from "../../lib/store";
import { Icon } from "../../ui/Icon";
import { Button, Checkbox, Dialog, IconButton } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { orGone, putStates } from "./data";
import "./submod.css";

const NONE: LooseFix[] = [];
const found = new Map<GameId, LooseFix[]>();
const asked = new Set<GameId>();
const subs = new Set<() => void>();
function put(game: GameId, list: LooseFix[]) { found.set(game, list); subs.forEach((f) => f()); }

/** Fixes the player left where they are, by mod id. */
const leftKey = (game: GameId) => `${game}.fixesLeft`;
const readLeft = async (game: GameId): Promise<string[]> => { try { return JSON.parse((await settings.get(leftKey(game))) ?? "[]") as string[]; } catch { return []; } };

async function look(game: GameId) {
  try { const [list, left] = await Promise.all([installs.looseFixes(game), readLeft(game)]); put(game, list.filter((f) => !left.includes(f.modId))); }
  catch { /* no Mods folder to look in */ }
}

function useLoose(game: GameId, ready: boolean): LooseFix[] {
  useEffect(() => {
    if (!ready || asked.has(game)) return;
    asked.add(game);
    void look(game);
  }, [game, ready]);
  return useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => found.get(game) ?? NONE);
}

async function leave(game: GameId, list: LooseFix[]) {
  const every = found.get(game) ?? NONE;
  put(game, every.filter((f) => !list.includes(f)));
  try { await settings.set(leftKey(game), JSON.stringify([...new Set([...(await readLeft(game)), ...list.map((f) => f.modId)])])); }
  catch (e) { put(game, every); toast(errorText(e), true); }
}

/** Put the picked ones into their mods and leave the rest. One that can't go in stops it; those before it stay in, with Undo. */
async function moveIn(game: GameId, list: LooseFix[], picked: LooseFix[]): Promise<boolean> {
  let done: Array<{ fix: LooseFix; undo: string | null; was: ModStates }> = [];
  const show = () => { emitApp({ type: "library-refresh", game }); return look(game); };
  const put1 = async () => {
    done = [];
    const notes: string[] = [];
    try {
      for (const fix of picked) {
        const o = await installs.moveFixIn(game, fix.modId, fix.into);
        done.push({ fix, undo: o.undo, was: o.was });
        notes.push(...o.notes);
      }
    } finally {
      if (notes.length) toast(notesText(notes), true);
      await show();
    }
  };
  let failed: unknown;
  try { await put1(); } catch (e) { failed = e; }
  const one = done.length === 1 ? done[0]!.fix : undefined;
  if (done.length) record({
    label: one ? t("{name} went into {mod}", { name: one.name, mod: one.intoName }) : tn(done.length, "Put {n} fix where it belongs", "Put {n} fixes where they belong"),
    undo: async () => {
      try {
        for (const d of [...done].reverse()) {
          if (d.undo) await backups.restore(d.undo);
          const tr = (await library.trash(game)).find((x) => x.modId === d.fix.modId);
          if (tr) await library.trashRestore(tr.id);
          await putStates(game, d.was);
        }
      } catch (e) { throw orGone(e); }
      finally { await show(); }
    },
    redo: put1,
  });
  if (failed) { toast(errorText(failed), true); return false; }
  const rest = list.filter((f) => !picked.includes(f));
  if (rest.length) await leave(game, rest);
  return true;
}

/** The row. Nothing when every fix is where it belongs, or once it has been answered. */
export function LooseFixNote({ game, ready }: { game: GameId; ready: boolean }) {
  const list = useLoose(game, ready);
  const [open, setOpen] = useState(false);
  if (!list.length) return null;
  return (
    <div className="char-note">
      <Icon name="layers" />
      <span>{tn(list.length, "{n} fix is installed as a separate mod.", "{n} fixes are installed as separate mods.")}</span>
      <Button size="sm" onClick={() => setOpen(true)} title={t("Shows first what goes where")}>{list.length === 1 ? t("Put it where it belongs") : t("Put them where they belong")}</Button>
      <IconButton icon="x" size="sm" label={t("Leave them as they are")} onClick={() => void leave(game, list)} />
      {open && <LooseDialog game={game} list={list} onClose={() => setOpen(false)} />}
    </div>
  );
}

function LooseDialog({ game, list, onClose }: { game: GameId; list: LooseFix[]; onClose: () => void }) {
  const [out, setOut] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const picked = list.filter((f) => !out.includes(f.modId));
  const go = async () => { setBusy(true); const ok = await moveIn(game, list, picked); setBusy(false); if (ok) onClose(); };
  return (
    <Dialog title={t("Fixes that belong in another mod")} icon="layers" locked={busy ? t("Putting the files in") : undefined} onClose={onClose} footer={<>
      <Button variant="ghost" disabled={busy} onClick={() => { onClose(); void leave(game, list); }}>{t("Leave them as they are")}</Button>
      <span className="grow" />
      <Button variant="primary" busy={busy} disabled={!picked.length} onClick={() => void go()}>{tn(picked.length, "Put {n} in", "Put {n} in")}</Button>
    </>}>
      <p className="hint submod-intro">{t("Each of these brings only some of the files it needs, and one of your mods has the rest. Put in, the files go over the ones there. Undo brings both back.")}</p>
      <div className="submod-list split-list" role="group" aria-label={t("Mods")}>
        {list.map((f) => (
          <Checkbox key={f.modId} checked={!out.includes(f.modId)} disabled={busy} onChange={(on) => setOut((l) => (on ? l.filter((x) => x !== f.modId) : [...l, f.modId]))}
            label={<span className="submod-t"><span className="submod-name">{f.name}</span><span className="submod-sub hint">{t("goes into {mod}", { mod: f.intoName })}</span></span>} />
        ))}
      </div>
    </Dialog>
  );
}
