// Mods another manager kept as one that gachamod once took in part by part ("body" and "face" as two mods): a row on the
// Mods page offers to put them back together, with the list to look at first. Each can be left out, one Undo takes all of
// them apart again, and the answer is remembered (library/splits.rs). Owner: LIBRARY area.
import { useEffect, useState, useSyncExternalStore } from "react";
import { useAdult } from "../../lib/adult";
import { errorText, library, type GameId, type Split } from "../../lib/api";
import { record } from "../../lib/history";
import { t, tn } from "../../lib/i18n";
import { notesText, oxford } from "../../lib/notes";
import { useProgress } from "../../lib/progress";
import { emitApp } from "../../lib/store";
import { Icon } from "../../ui/Icon";
import { Button, Checkbox, Dialog, IconButton } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { orGone } from "./data";
import { Preview, pictureAs } from "./Preview";
import "./submod.css";

const NONE: Split[] = [];
const found = new Map<GameId, Split[]>();
const asked = new Set<GameId>();
const subs = new Set<() => void>();
function put(game: GameId, list: Split[]) { found.set(game, list); subs.forEach((f) => f()); }

async function look(game: GameId) {
  try { put(game, await library.splits(game)); } catch { /* no Mods folder to look in */ }
}

/** The game's split mods, looked for once the library has been read. */
function useSplits(game: GameId, ready: boolean): Split[] {
  useEffect(() => {
    if (!ready || asked.has(game)) return;
    asked.add(game);
    void look(game);
  }, [game, ready]);
  return useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => found.get(game) ?? NONE);
}

async function leave(game: GameId, list: Split[]) {
  const every = found.get(game) ?? NONE;
  put(game, every.filter((s) => !list.includes(s)));
  try { await library.leaveSplits(game, list.map((s) => s.folder)); } catch (e) { put(game, every); toast(errorText(e), true); }
}

/** Put the picked ones together and leave the rest as they are. False when none of them could be. */
async function putTogether(game: GameId, list: Split[], picked: Split[]): Promise<boolean> {
  const folders = picked.map((s) => s.folder);
  try {
    let done = await library.putTogether(game, folders);
    const rest = list.filter((s) => !picked.includes(s)).map((s) => s.folder);
    if (rest.length) await library.leaveSplits(game, rest);
    const show = () => emitApp({ type: "library-refresh", game });
    show();
    await look(game);
    if (done.notes.length) toast(notesText(done.notes), !done.mods.length);
    const n = done.mods.length;
    if (!n) return false;
    record({
      label: tn(n, "Put {n} split mod back together", "Put {n} split mods back together"),
      undo: async () => { try { await library.takeApart(game, done.undo); } catch (e) { throw orGone(e); } show(); },
      redo: async () => { done = await library.putTogether(game, folders); show(); },
    });
    return true;
  } catch (e) { toast(errorText(e), true); return false; }
}

/** The row on the Mods page. Nothing when no mod is split, or once it has been answered. `character`: only the ones of
 *  this character, for their own screen. */
export function SplitNote({ game, ready, character }: { game: GameId; ready: boolean; character?: string }) {
  const every = useSplits(game, ready);
  const list = character === undefined ? every : every.filter((s) => s.character?.toLowerCase() === character.toLowerCase());
  const [open, setOpen] = useState(false);
  if (!list.length) return null;
  return (
    <div className="char-note">
      <Icon name="layers" />
      <span>{tn(list.length, "{n} mod is split into parts.", "{n} mods are split into parts.")}</span>
      <Button size="sm" onClick={() => setOpen(true)} title={t("Shows the list first")}>{t("Put them together")}</Button>
      <IconButton icon="x" size="sm" label={t("Leave them as they are")} onClick={() => void leave(game, list)} />
      {open && <SplitDialog game={game} list={list} onClose={() => setOpen(false)} />}
    </div>
  );
}

/** What is on afterwards that isn't now, and the other way round: only for a mod that will be on. */
function changes(s: Split): string[] {
  const names = (of: Split["parts"]) => oxford(of.map((p) => p.name));
  if (!s.parts.some((p) => p.now)) return [];
  const more = s.parts.filter((p) => p.on && !p.now), less = s.parts.filter((p) => p.now && !p.on);
  return [more.length ? t("Will be on too: {names}", { names: names(more) }) : "", less.length ? t("Will be off: {names}", { names: names(less) }) : ""].filter(Boolean);
}

function SplitDialog({ game, list, onClose }: { game: GameId; list: Split[]; onClose: () => void }) {
  const [out, setOut] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const fill = useProgress("mods_put_together");
  const adult = useAdult();
  const picked = list.filter((s) => !out.includes(s.folder));
  const go = async () => {
    setBusy(true);
    const ok = await putTogether(game, list, picked);
    setBusy(false);
    if (ok) onClose();
  };
  return (
    <Dialog title={t("Put split mods back together")} icon="layers" locked={busy ? t("Putting mods back together") : undefined} onClose={onClose} footer={<>
      <Button variant="ghost" disabled={busy} onClick={() => { onClose(); void leave(game, list); }}>{t("Leave them as they are")}</Button>
      <span className="grow" />
      <Button variant="primary" busy={busy} progress={fill} disabled={!picked.length} onClick={() => void go()}>{tn(picked.length, "Put {n} together", "Put {n} together")}</Button>
    </>}>
      <p className="hint submod-intro">{t("Each of these was one mod in your other mod manager. Together again, the parts turn on and off as one, and the mod's details still have a switch for each. Untick the ones you want to leave as they are.")}</p>
      <div className="submod-list split-list" role="group" aria-label={t("Mods")}>
        {list.map((s) => (
          <Checkbox key={s.folder} checked={!out.includes(s.folder)} disabled={busy} title={s.folder}
            onChange={(on) => setOut((l) => (on ? l.filter((f) => f !== s.folder) : [...l, s.folder]))}
            label={<>
              <Preview className="submod-img" {...pictureAs(adult({ id: s.page, name: s.name, nsfw: s.nsfw }), s.preview)} icon="mods" />
              <span className="submod-t">
                <span className="submod-name">{s.name}</span>
                <span className="submod-sub hint">{oxford(s.parts.map((p) => (p.on ? p.name : t("{name} (off at first)", { name: p.name }))))}{s.character && ` · ${s.character}`}</span>
                {changes(s).map((c) => <span key={c} className="split-new">{c}</span>)}
                {s.apart.length > 0 && <span className="submod-sub hint">{tn(s.apart.length, "{names} stays a separate mod", "{names} stay separate mods", { names: oxford(s.apart) })}</span>}
              </span>
            </>} />
        ))}
      </div>
    </Dialog>
  );
}
