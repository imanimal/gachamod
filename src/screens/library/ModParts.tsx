// A mod's parts in its drawer: the folders inside it with their own inis (an archive's several mods installed as
// one), each with an on/off switch and Undo. Shows nothing for a mod without parts. The drawer stays open when another
// mod opens in it, so the last mod's parts go at once, and a read that takes a moment says so. Owner: LIBRARY area.
import { useEffect, useState } from "react";
import { errorText, library, type GameId, type ModEntry, type ModPart } from "../../lib/api";
import { record } from "../../lib/history";
import { Panel, Toggle, Waiting, formatBytes } from "../../ui/kit";
import { t, tn } from "../../lib/i18n";
import { toast } from "../../ui/toast";
import { publish } from "./data";

/** How long a read of another mod's parts goes unannounced: most answer well before, and a mod without parts shows
 *  nothing, so a wait line that came and went at once would only blink. */
const QUIET_MS = 300;

export function ModParts({ game, mod }: { game: GameId; mod: ModEntry }) {
  const of = `${game}/${mod.id}`;
  // the parts and the mod they belong to, so another mod's never show
  const [read, setRead] = useState<{ of: string; parts: ModPart[] } | null>(null);
  const setParts = (parts: ModPart[]) => setRead({ of, parts });
  const [busy, setBusy] = useState(false);
  // the mod whose read has taken longer than QUIET_MS
  const [slow, setSlow] = useState<string | null>(null);
  // read again when the mod changes (a toggle, a rescan, an undo)
  useEffect(() => {
    let live = true;
    library.parts(game, mod.id).then((p) => { if (live) setRead({ of, parts: p }); }).catch(() => { if (live) setRead({ of, parts: [] }); });
    return () => { live = false; };
  }, [game, mod.id, mod.iniCount, mod.sizeBytes, mod.path, of]);
  useEffect(() => {
    const id = window.setTimeout(() => setSlow(of), QUIET_MS);
    return () => window.clearTimeout(id);
  }, [of]);
  const parts = read?.of === of ? read.parts : null;
  if (!parts) return slow === of ? <Panel title={t("Parts")} icon="layers" className="mi-panel mod-parts"><Waiting what={t("Reading the mod's parts")} /></Panel> : null;
  if (parts.length === 0) return null;

  /** Switch a part by name (its folder name changes each time). */
  const flip = async (name: string, on: boolean) => {
    const now = await library.parts(game, mod.id);
    const p = now.find((x) => x.name === name);
    if (!p) throw new Error(t("{part} isn't in {mod} anymore", { part: name, mod: mod.name }));
    const m = await library.setPart(game, mod.id, p.folder, on);
    publish(game, { changed: [m], removed: [], notes: [] });
    setParts(await library.parts(game, mod.id));
  };
  const set = async (p: ModPart, on: boolean) => {
    setBusy(true);
    try {
      await flip(p.name, on);
      // the part's switch shows it: Ctrl+Z still undoes it
      record({ label: on ? t("Turned on {part} in {mod}", { part: p.name, mod: mod.name }) : t("Turned off {part} in {mod}", { part: p.name, mod: mod.name }), undo: () => flip(p.name, !on), redo: () => flip(p.name, on) }, true);
    } catch (e) { toast(errorText(e), true); }
    finally { setBusy(false); }
  };

  const on = parts.filter((p) => p.enabled).length;
  return (
    <Panel title={t("Parts")} icon="layers" className="mi-panel mod-parts" count={t("{on} of {n} on", { on, n: parts.length })}>
      <p className="hint">{t("Folders inside this mod that have an .ini. A part that's off isn't loaded, and the rest of the mod stays on.")}</p>
      <div className="mod-parts-list">
        {parts.map((p) => (
          <Toggle key={p.name} checked={p.enabled} disabled={busy} onChange={(v) => void set(p, v)}
            label={p.name} hint={tn(p.iniCount, "{n} ini, {size}", "{n} inis, {size}", { size: formatBytes(p.sizeBytes) })} />
        ))}
      </div>
    </Panel>
  );
}
