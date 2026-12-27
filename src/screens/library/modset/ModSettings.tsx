// The settings of a mod that brings a program, as controls in its details (known.ts says which mods). They are saved into the mod's own ini, in
// its folder and in the game; the mod reads them when the game starts. A change shows on the control at once and is one step to undo.
// Owner: LIBRARY area.
import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import { codeMods, errorText, type GameId, type ModEntry, type ModIni } from "../../../lib/api";
import { record } from "../../../lib/history";
import { t } from "../../../lib/i18n";
import { useGames } from "../../../lib/store";
import { ColorPicker } from "../../../ui/ColorPicker";
import { Icon } from "../../../ui/Icon";
import { IconButton, Panel, Segmented, Toggle } from "../../../ui/kit";
import { toast } from "../../../ui/toast";
import { hexOf, knownIn, rgbOf, valueOf, written, type KnownIni, type SetRow } from "./known";
import "./modset.css";

/** Open drawers hear every save, an Undo from elsewhere too. */
const subs = new Set<(modId: string, inis: ModIni[]) => void>();
async function save(game: GameId, modId: string, file: string, section: string, values: Record<string, string>) {
  const inis = await codeMods.setSettings(game, modId, file, Object.entries(values).map(([key, value]) => ({ section, key, value })));
  subs.forEach((f) => f(modId, inis));
}

export function ModSettings({ game, mod }: { game: GameId; mod: ModEntry }) {
  const [inis, setInis] = useState<ModIni[]>([]);
  useEffect(() => {
    if (!mod.code) return;
    let live = true;
    const heard = (id: string, l: ModIni[]) => { if (id === mod.id) setInis(l); };
    subs.add(heard);
    codeMods.settings(game, mod.id).then((l) => { if (live) setInis(l); }, (e) => console.warn("A mod's settings:", errorText(e)));
    return () => { live = false; subs.delete(heard); };
  }, [game, mod.id, mod.code, mod.version, mod.source?.fileId]);
  return <>{knownIn(inis).map(({ ini, known, rows }) => <OneIni key={ini.file} game={game} mod={mod} ini={ini} known={known} rows={rows} />)}</>;
}

function OneIni({ game, mod, ini, known, rows }: { game: GameId; mod: ModEntry; ini: ModIni; known: KnownIni; rows: SetRow[] }) {
  const running = !!useGames().find((g) => g.id === game)?.running;
  // what was picked and isn't in the file yet: a slider sends its last place, not every one on the way
  const [mine, setMine] = useState<Record<string, string>>({});
  const [changed, setChanged] = useState(false);
  const wait = useRef(0), due = useRef<Record<string, string>>({});
  const saved = (key: string) => valueOf(ini, known.section, key) ?? "";
  const now = (key: string) => mine[key] ?? saved(key);
  const was = useRef(saved);
  was.current = saved;

  const send = useCallback(async () => {
    window.clearTimeout(wait.current);
    const values = due.current;
    due.current = {};
    const before = Object.fromEntries(Object.keys(values).map((k) => [k, was.current(k)]));
    try {
      if (Object.keys(values).some((k) => values[k] !== before[k])) {
        await save(game, mod.id, ini.file, known.section, values);
        setChanged(true);
        record({ label: t("Changed the settings of {mod}", { mod: mod.name }), brief: t("Changed the mod's settings"),
          undo: () => save(game, mod.id, ini.file, known.section, before), redo: () => save(game, mod.id, ini.file, known.section, values) }, true);
      }
    } catch (e) { toast(t("Couldn't save the mod's settings. {error}", { error: errorText(e) }), true); }
    // the file says how it is now, unless something newer waits already
    setMine((m) => Object.fromEntries(Object.entries(m).filter(([k]) => k in due.current)));
  }, [game, mod.id, mod.name, ini.file, known.section]);
  const put = (values: Record<string, string>, soon = false) => {
    setMine((m) => ({ ...m, ...values }));
    Object.assign(due.current, values);
    window.clearTimeout(wait.current);
    if (soon) wait.current = window.setTimeout(() => void send(), 400); else void send();
  };
  // a drawer that closes meanwhile still saves
  const last = useRef(send);
  last.current = send;
  useEffect(() => () => { if (Object.keys(due.current).length) void last.current(); }, []);

  return (
    <Panel title={t("Settings")} icon="settings" className="mi-panel modset">
      {known.note && <p className="hint modset-note"><Icon name="warn" /><span>{known.note}</span></p>}
      {rows.map((r) => <OneRow key={r.kind === "colour" ? r.keys[0] : r.key} row={r} now={now} put={put} off={!!r.unless && now(r.unless[0]) === r.unless[1]} />)}
      {running && changed && <p className="hint" role="status">{t("Shows when the game starts again.")}</p>}
    </Panel>
  );
}

function OneRow({ row: r, now, put, off }: { row: SetRow; now: (key: string) => string; put: (v: Record<string, string>, soon?: boolean) => void; off: boolean }) {
  const [picker, setPicker] = useState<HTMLElement | null>(null);
  if (r.kind === "switch") return <Toggle checked={Number(now(r.key)) > 0} onChange={(v) => put({ [r.key]: v ? "1" : "0" })} label={r.label} hint={r.hint} disabled={off} />;
  const name = <span className="modset-l"><span>{r.label}</span>{r.hint && <span className="hint">{r.hint}</span>}</span>;
  if (r.kind === "pick") {
    return <div className="modset-row is-pick">{name}<Segmented size="sm" value={now(r.key)} options={r.options} label={r.label} disabled={off} onChange={(v) => put({ [r.key]: v })} /></div>;
  }
  if (r.kind === "colour") {
    const hex = hexOf(r.keys.map(now));
    return (
      <div className="modset-row">
        {name}
        <button type="button" className="swatch modset-colour" style={{ "--c": hex } as CSSProperties} title={t("Pick a colour")} aria-label={`${r.label}: ${hex}`} onClick={(e) => setPicker(picker ? null : e.currentTarget)} />
        {picker && <ColorPicker anchor={picker} value={hex} label={r.label} onClose={() => setPicker(null)} onPick={(h) => { const rgb = rgbOf(h); put(Object.fromEntries(r.keys.map((k, i) => [k, rgb[i]!])), true); }} />}
      </div>
    );
  }
  const n = Math.max(r.min, Math.min(r.max, Number(now(r.key)) || 0)), to = (v: number) => put({ [r.key]: written(r, v) }, true);
  const said = n <= 0 ? t("Off") : `${Math.round((n / r.full) * 100)}%`;
  return (
    <div className={`modset-row is-slider${off ? " is-off" : ""}`}>
      {name}
      <IconButton size="sm" icon="minus" disabled={off || n <= r.min} label={t("Less {what}", { what: r.label.toLowerCase() })} onClick={() => to(n - r.step)} />
      <input type="range" className="cpick-range" min={r.min} max={r.max} step={r.step} value={n} disabled={off} aria-label={r.label} aria-valuetext={said} style={{ "--track": "var(--surface-3)" } as CSSProperties}
        onChange={(e) => to(+e.target.value)} />
      <IconButton size="sm" icon="plus" disabled={off || n >= r.max} label={t("More {what}", { what: r.label.toLowerCase() })} onClick={() => to(n + r.step)} />
      <span className="modset-n">{said}</span>
    </div>
  );
}
