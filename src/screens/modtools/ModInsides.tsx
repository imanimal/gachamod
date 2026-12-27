// The "Keys and options" part of a mod's drawer: options with pickers, problems, conflicts, readmes. The keys themselves are
// edited by ui/KeyEditor.tsx above it. Owner: MODTOOLS area. LIBRARY's mod drawer renders it.
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { emitApp, go, useGame } from "../../lib/store";
import { backups, errorKind, errorText, modtools, type MergedInfo, type ModEntry, type ModInspect, type Problem, type VarInfo } from "../../lib/api";
import { loadsItself } from "../../lib/games";
import { record } from "../../lib/history";
import { useProgress } from "../../lib/progress";
import { Badge, Button, IconButton, Panel, Segmented, Select, Skeleton, Toggle, Waiting, formatBytes, type Tone } from "../../ui/kit";
import { t, tb, tn } from "../../lib/i18n";
import { toast } from "../../ui/toast";
import { saved } from "../../ui/motion";
import { partName } from "../fixes/cards";
import { dropShared, ignoreConflict, ignoreConflicts, turnOff } from "./toolsBadge";
import { versionLine } from "../browse/versions";
import { FixButton } from "./FixButton";
import { KeepRows } from "./PickRows";
import { problemKey } from "./problems";
import { keysChanged, onKeysChanged } from "../../ui/KeyEditor";
import { Icon } from "../../ui/Icon";
import { ModChanges } from "../library/ModChanges";
import "./modtools.css";

const varKey = (v: { ini: string; var: string }) => `${v.ini}|${v.var}`;

export const severityTone = (s: string): Tone => (s === "bad" ? "bad" : s === "warn" ? "warn" : "info");
export const severityLabel = (s: string) => (s === "bad" ? t("Broken") : s === "warn" ? t("Warning") : t("Note"));
export const severityHint = (s: string) => (s === "bad"
  ? t("Part of the mod won't show, or shows wrong, in game")
  : s === "warn" ? t("The mod works, but this part may not, or only in some cases") : t("Doesn't change how the mod looks in game"));

/** A problem gachamod is sure of: a red one, or a missing ORFix call. That one stays a warning so old mods don't fill
 *  the badges, but its check is exact (textures set by slot, no call anywhere in the mod) and the mod draws wrong
 *  colors in game. The mod's details show these at the top, not down in Problems. */
export const certain = (p: Problem) => p.severity === "bad" || p.kind === "missing_orfix";

/** `onCertain` gets the problems gachamod is sure of each time the mod is read, and Problems leaves them out. `first` is the
 *  one its card in Mods > Problems is about (its problemKey), which goes with them, before the others. */
export function ModInsides({ mod, onCertain, first }: { mod: ModEntry; onCertain?: (problems: Problem[]) => void; first?: string }) {
  const game = useGame();
  const running = !!game?.running;
  const [data, setData] = useState<ModInspect | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [reload, setReload] = useState(0);
  // the mod this component shows now, so answers for an earlier mod are dropped
  const current = useRef(mod.id);
  current.current = mod.id;

  useEffect(() => {
    let live = true;
    setFailed(null);
    modtools.inspect(mod.game, mod.id)
      .then((d) => { if (live) setData(d); })
      .catch((e) => { if (live) { setData(null); setFailed(errorKind(e) === "todo" ? t("Toggles and options show here once the library is ready.") : errorText(e)); } });
    return () => { live = false; };
  }, [mod.game, mod.id, mod.enabled, reload]);
  // a fix or its Undo changed this mod's files
  useEffect(() => onKeysChanged((g, id) => { if (g === mod.game && id === mod.id) setReload((n) => n + 1); }), [mod.game, mod.id]);

  const shown = data && data.modId === mod.id ? data : null;
  const isFirst = useCallback((p: Problem) => problemKey(p) === first, [first]);
  useEffect(() => { onCertain?.((shown?.problems ?? []).filter((p) => certain(p) || isFirst(p)).sort((a, b) => Number(isFirst(b)) - Number(isFirst(a)))); }, [shown, onCertain, isFirst]);
  // the backups don't need the mod read, so they show while it loads or when reading it failed
  const changes = <ModChanges mod={mod} tick={reload} onChanged={() => setReload((n) => n + 1)} />;
  if (failed) {
    return (
      <>
        <div className="mi mi-failed">
          <p className="muted">{failed}</p>
          <Button size="sm" variant="ghost" icon="refresh" onClick={() => setReload((n) => n + 1)}>{t("Try again")}</Button>
        </div>
        {changes}
      </>
    );
  }
  if (!shown) {
    return (
      <>
        <Waiting className="mi mi-loading" what={t("Reading the mod's files")}>
          <Skeleton h="1.2rem" w="40%" /><Skeleton h="2.4rem" /><Skeleton h="2.4rem" />
        </Waiting>
        {changes}
      </>
    );
  }

  const options = shown.vars.filter((v) => v.persist);
  const rest = onCertain ? shown.problems.filter((p) => !certain(p) && !isFirst(p)) : shown.problems;
  return (
    <div className="mi">
      {shown.keys.length === 0 && options.length === 0 && (
        <p className="mi-none muted">{t("This mod has no toggles or options.")}</p>
      )}
      {options.length > 0 && (
        <Options mod={mod} vars={options} running={running} stillCurrent={() => current.current === mod.id}
          onSaved={(v, value) => setData((d) => d && d.modId === mod.id ? { ...d, vars: d.vars.map((x) => varKey(x) === varKey(v) ? { ...x, current: value } : x) } : d)} />
      )}
      {shown.merged && <Merged mod={mod} info={shown.merged} running={running} />}
      {rest.length > 0 && <Problems mod={mod} problems={rest} onFixed={() => setReload((n) => n + 1)} />}
      {changes}
      {shown.conflicts.length > 0 && (
        <Conflicts mod={mod} data={shown} onDone={() => { emitApp({ type: "library-refresh", game: mod.game }); setReload((n) => n + 1); }} />
      )}
      {shown.readmes.length > 0 && (
        <Panel title={t("Readme")} icon="file" className="mi-panel mi-readmes">
          {shown.readmes.map(([name, text]) => (
            <details key={name} className="mi-readme">
              <summary className="mi-readme-h">{name}</summary>
              <pre className="mi-readme-t mono">{text}</pre>
            </details>
          ))}
        </Panel>
      )}
    </div>
  );
}

// ── options ──

function Options({ mod, vars, running, stillCurrent, onSaved }:
  { mod: ModEntry; vars: VarInfo[]; running: boolean; stillCurrent: () => boolean; onSaved: (v: VarInfo, value: string) => void }) {
  const rows = useRef(new Map<string, HTMLElement>());
  const [pending, setPending] = useState<Record<string, string>>({});

  const change = useCallback((v: VarInfo, value: string) => {
    const k = varKey(v);
    setPending((p) => ({ ...p, [k]: value }));
    modtools.setVar(mod.game, mod.id, { ini: v.ini, var: v.var, value })
      .then(() => {
        if (!stillCurrent()) return;
        onSaved(v, value);
        saved(rows.current.get(k));
      })
      .catch((e) => { if (stillCurrent()) toast(errorText(e), true); })
      .finally(() => { if (stillCurrent()) setPending((p) => { const n = { ...p }; delete n[k]; return n; }); });
  }, [mod.game, mod.id, stillCurrent, onSaved]);

  return (
    <Panel title={t("Options")} icon="sliders" className="mi-panel mi-opts-panel">
      {running && <p className="mi-running hint">{t("Close the game to change options.")}</p>}
      <fieldset className="mi-opts" disabled={running}>
        {vars.map((v) => {
          const k = varKey(v);
          const value = pending[k] ?? v.current ?? v.default ?? v.values[0] ?? "0";
          const ref = (el: HTMLElement | null) => { if (el) rows.current.set(k, el); else rows.current.delete(k); };
          const title = v.default !== null ? t("${var} in {ini}, default {value}", { var: v.var, ini: v.ini, value: v.default }) : t("${var} in {ini}", { var: v.var, ini: v.ini });
          if (v.kind === "switch") {
            return (
              <div key={k} ref={ref} className="mi-opt mi-opt-switch" title={title}>
                <Toggle checked={value === "1"} disabled={running} onChange={(on) => change(v, on ? "1" : "0")} label={v.label} />
              </div>
            );
          }
          const values = v.values.includes(value) ? v.values : [...v.values, value];
          // a merged mod's swap values are its variants: show their names
          const opts = values.map((x) => ({ value: x, label: v.names?.[x] ?? x }));
          return (
            <div key={k} ref={ref} className="mi-opt mi-opt-list" title={title}>
              <span className="mi-opt-l">{v.label}</span>
              {values.length <= 5 && !v.names
                ? <Segmented size="sm" label={v.label} value={value} options={opts} onChange={(x) => change(v, x)} />
                : <Select title={v.label} value={value} options={opts} onChange={(x) => change(v, x)} />}
            </div>
          );
        })}
      </fieldset>
    </Panel>
  );
}

// ── merged mods ──

/** A mod made of several by the merge script: what's inside, and splitting it back into separate mods. */
function Merged({ mod, info, running }: { mod: ModEntry; info: MergedInfo; running: boolean }) {
  const [busy, setBusy] = useState(false);
  const splitFill = useProgress(busy && "merged_split");
  const n = info.variants.length;
  const split = async () => {
    setBusy(true);
    try {
      const r = await modtools.splitMerged(mod.game, mod.id);
      emitApp({ type: "library-refresh", game: mod.game });
      let backup = r.backup;
      const flip = async () => { backup = await backups.restore(backup.id); emitApp({ type: "library-refresh", game: mod.game }); };
      record({
        label: tn(r.mods.length, "Split {name} into {n} mod", "Split {name} into {n} mods", { name: mod.name }),
        brief: tn(r.mods.length, "Split the mod into {n} mod", "Split the mod into {n} mods"),
        undo: flip, redo: flip,
      });
      if (r.notes.length) toast(r.notes.map((note) => tb(note)).join(". "), true);
    } catch (e) { toast(errorText(e), true); } finally { setBusy(false); }
  };
  const why = running ? t("Close the game first") : info.blocked ? tb(info.blocked) : null;
  return (
    <Panel title={t("Merged mod")} icon="layers" className="mi-panel mi-merged">
      <p className="hint">{tn(n, "Made from {n} mod: {names}", "Made from {n} mods: {names}", { names: info.variants.map((v) => v.name).join(", ") })}</p>
      <div className="row">
        <Button icon="layers" busy={busy} progress={splitFill} disabled={!!why} onClick={() => void split()}
          title={why ?? t("Each one becomes a separate mod with a card. The one showing now stays on. Undo puts the merged mod back")}>
          {tn(n, "Split into {n} mod", "Split into {n} mods")}
        </Button>
        {!why && info.copyFiles > 0 && (
          <span className="hint">{tn(info.copyFiles, "Copies {n} shared file ({size})", "Copies {n} shared files ({size})", { size: formatBytes(info.copyBytes) })}</span>
        )}
        {why && <span className="hint">{why}</span>}
      </div>
    </Panel>
  );
}

// ── problems and conflicts ──

function Problems({ mod, problems, onFixed }: { mod: ModEntry; problems: Problem[]; onFixed: () => void }) {
  const [busy, setBusy] = useState<string | null>(null);
  const live = useRef(true);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  const run = async (key: string, job: () => Promise<unknown>) => {
    setBusy(key);
    try { await job(); } finally { if (live.current) setBusy(null); }
  };
  const m = { modId: mod.id, name: mod.name, enabled: mod.enabled, source: mod.source, problems };
  // warnings don't count, the same as the red count on Mods
  const broken = problems.filter((p) => p.severity === "bad").length;
  return (
    <Panel title={t("Problems")} icon="warn" className="mi-panel mi-problems" count={broken || undefined}>
      <ul className="mi-prob-list">
        {problems.map((p, i) => (
          <li key={`${p.kind}-${i}`} className={`mi-prob mi-prob-${p.severity}`}>
            <Badge tone={severityTone(p.severity)} title={severityHint(p.severity)}>{severityLabel(p.severity)}</Badge>
            <span className="mi-prob-t">{tb(p.detail)}</span>
            {p.fix && <FixButton game={mod.game} m={m} fix={p.fix} votes={p.votes} busyKey={`f${i}`} busy={busy} run={run} onDone={onFixed} />}
          </li>
        ))}
      </ul>
    </Panel>
  );
}

/** The problems gachamod is sure of, at the top of a mod's details, each with its fix. `act`: what the card in Mods > Problems
 *  offers for the first one, when that isn't a fix of the files. */
export function TopProblems({ mod, problems, act }: { mod: ModEntry; problems: Problem[]; act?: ReactNode }) {
  const [busy, setBusy] = useState<string | null>(null);
  const live = useRef(true);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  const run = async (key: string, job: () => Promise<unknown>) => {
    setBusy(key);
    try { await job(); } finally { if (live.current) setBusy(null); }
  };
  const m = { modId: mod.id, name: mod.name, enabled: mod.enabled, source: mod.source, problems };
  return (
    <div className={`note ${problems.some((p) => p.severity === "bad") ? "t-bad" : "t-warn"} mod-drawer-health`} role="status">
      <Icon name="warn" />
      <div className="mod-drawer-health-t">
        <strong>{tn(problems.length, "This mod has a problem", "This mod has {n} problems")}</strong>
        {problems.map((p, i) => (
          <span key={`${p.kind}-${i}`} className="mod-drawer-problem">
            <span>{p.fix?.kind === "version" ? versionLine(p.fix, true) : tb(p.detail)}</span>
            {i === 0 && act}
            {p.fix?.kind === "keep" ? <KeepRows game={mod.game} m={m} p={p} />
              : p.fix && <FixButton game={mod.game} m={m} fix={p.fix} votes={p.votes} busyKey={`top${i}`} busy={busy} run={run} onDone={() => keysChanged(mod.game, mod.id)} />}
          </span>
        ))}
      </div>
    </div>
  );
}

/** "14 shared parts", which opens to the list of them by the names the mod gives them. A few names usually say it
 *  all: "ZhuYuan.Body.IB" on an Anby mod means both mods also change Zhu Yuan. */
export function SharedParts({ n, parts }: { n: number; parts?: string[] }) {
  const [all, setAll] = useState(false);
  const count = <span className="hint">{tn(n, "{n} shared part", "{n} shared parts")}</span>;
  if (!parts?.length) return <span className="mi-conf-n">{count}</span>;
  // the names stand there; a long list shows its first ones, never a button for a single one more
  const shown = all || parts.length <= PARTS_SHOWN + 1 ? parts : parts.slice(0, PARTS_SHOWN), more = n - shown.length;
  return (
    <div className="mi-parts">
      {count}
      <ul className="mi-parts-l">
        {shown.map((p) => { const name = partName(p); return <li key={p} title={name ? /\(([0-9a-f]{8})\)$/i.exec(p)?.[1] : undefined} className={name ? undefined : "mono"}>{name ?? p}</li>; })}
        {more > 0 && <li className="is-more">{shown.length < parts.length ? <button type="button" className="link-btn" onClick={() => setAll(true)}>{t("and {n} more", { n: more })}</button> : t("and {n} more", { n: more })}</li>}
      </ul>
    </div>
  );
}
/** How many shared parts stand there before the rest is one press away. */
const PARTS_SHOWN = 6;

function Conflicts({ mod, data, onDone }: { mod: ModEntry; data: ModInspect; onDone: () => void }) {
  const [busy, setBusy] = useState<string | null>(null);
  const live = useRef(true);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  const act = (tag: string, job: () => Promise<unknown>) => {
    setBusy(tag);
    job()
      .then(() => { if (live.current) onDone(); })
      .catch((e) => toast(errorText(e), true))
      .finally(() => { if (live.current) setBusy(null); });
  };
  const off = (ids: string[], names: string[], tag: string) => act(tag, () => turnOff(mod.game, ids, names));
  return (
    <Panel title={t("Conflicts")} icon="conflict" className="mi-panel mi-conflicts" count={data.conflicts.length}
      actions={<>
        {data.conflicts.length > 1 && (
          <Button size="sm" variant="ghost" icon="hide" busy={busy === "i:all"} disabled={!!busy}
            title={t("Ignore the conflicts with all these mods. Mods › Problems lists ignored ones under Ignored")}
            onClick={() => act("i:all", () => ignoreConflicts(mod.game, data.conflicts.map((c) => [mod.id, c.modId])))}>{t("Ignore all")}</Button>
        )}
        <Button size="sm" busy={busy === "all"} disabled={!!busy || !mod.enabled} icon="check"
          title={t("Turn off the other mods that change the same parts")}
          onClick={() => off(data.conflicts.map((c) => c.modId), data.conflicts.map((c) => c.name), "all")}>{t("Keep this one")}</Button>
      </>}>
      <ul className="mi-conf-list">
        {data.conflicts.map((c) => (
          <li key={c.modId} className="mi-conf">
            <div className="mi-conf-row">
              <button type="button" className="tp-link mi-conf-name" title={t("Open in Mods")} onClick={() => go({ view: "library", modId: c.modId })}>{c.name}</button>
              {(c.hashes?.length ?? 0) > 0 && !loadsItself(mod.game) && (
                <Button size="sm" variant="ghost" busy={busy === `d:${c.modId}`} disabled={!!busy}
                  title={tn(c.shared, "Take the {n} shared part out of {mod}, so {other} shows it and {mod} keeps the rest. Undo puts it back",
                    "Take the {n} shared parts out of {mod}, so {other} shows them and {mod} keeps the rest. Undo puts them back", { mod: mod.name, other: c.name })}
                  onClick={() => act(`d:${c.modId}`, () => dropShared(mod.game, mod.id, c.hashes!))}>{t("Remove from this mod")}</Button>
              )}
              <IconButton icon="hide" size="sm" label={t("Ignore the conflict with {name}. Mods › Problems lists ignored ones under Ignored", { name: c.name })} disabled={!!busy}
                onClick={() => act(`i:${c.modId}`, () => ignoreConflict(mod.game, [mod.id, c.modId], [mod.name, c.name]))} />
              <IconButton icon="power" size="sm" label={t("Turn off {name}", { name: c.name })} disabled={!!busy} onClick={() => off([c.modId], [c.name], c.modId)} />
            </div>
            <SharedParts n={c.shared} parts={c.parts} />
          </li>
        ))}
      </ul>
    </Panel>
  );
}
