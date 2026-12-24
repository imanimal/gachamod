// The Problems panel on Mods' Problems tab: broken parts of mods and warnings, each with its fix when gachamod has one,
// and a way to ignore the rest. The tab's search and filters (problemFilter.ts) narrow it, and Fix all and Ignore all
// then act on what is shown. A fix made here keeps its Undo on the mod's row (tools/MadeFixes.tsx). Owner: MODTOOLS
// area.
import { useEffect, useRef, useState } from "react";
import { useProgress } from "../../lib/progress";
import { useGame } from "../../lib/store";
import type { GameId, ModProblems, Problem } from "../../lib/api";
import { t, tb, tn } from "../../lib/i18n";
import { Badge, Button, Empty, Panel, Skeleton, Waiting } from "../../ui/kit";
import { FixButton } from "./FixButton";
import { severityHint, severityLabel, severityTone } from "./ModInsides";
import {
  autoFixes, downloadAgain, findOnline, fixAll, ignore, ignoreAll, ignoredProblems, isOldCopy, loadLint,
  needsDownload, shownProblems, unignore, useIgnored, useLint, useLintError,
} from "./problems";
import "./modtools.css";
import { ModLink } from "./ModLink";
import { OldCopies } from "./OldCopies";
import { updateInQueue } from "../library/actions";
import { useExcluded } from "../library/noAutoFix";
import { useQueueStep } from "../browse/cardQueue";
import { knownMod } from "../library/menus";
import { LooseFixNote } from "../library/LooseFixes";
import { madeFixesIn, useMadeFixes, type MadeFix } from "../../lib/fixes";
import { MadeFixes } from "../tools/MadeFixes";
import { filtering, filterWords, keptProblems, showsPanel, showsSeverity, textMatches, useProblemFilter } from "./problemFilter";

const rank = (s: string) => (s === "bad" ? 0 : s === "warn" ? 1 : 2);
const isLintFix = (f: MadeFix) => f.key.startsWith("lint:");
/** A lint fix's severity, from its key ("lint:<severity>:..."). */
const fixSeverity = (f: MadeFix) => f.key.split(":")[1] ?? "warn";

export function ProblemsPanel() {
  const game = useGame()?.id ?? null;
  const list = useLint(game);
  const error = useLintError(game);
  const ign = useIgnored();
  // mods excluded from automatic fixes: Fix all leaves them out, so its count does too
  const excluded = useExcluded(game);
  const filter = useProblemFilter();
  useMadeFixes();
  const [busy, setBusy] = useState<string | null>(null);
  const [checking, setChecking] = useState(false);
  // how many of Fix all's fixes are made, and how far a check is
  const [fixed, setFixed] = useState<number | null>(null);
  const checked = useProgress("lint_scan");
  const live = useRef(true);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  useEffect(() => { if (game) void loadLint(game); }, [game]);

  if (!game || !showsPanel(filter, "problems")) return null;
  const run = async (key: string, job: () => Promise<unknown>) => {
    setBusy(key);
    try { await job(); } finally { if (live.current) setBusy(null); }
  };
  const check = () => {
    setChecking(true);
    void loadLint(game).finally(() => { if (live.current) setChecking(false); });
  };

  const words = filterWords(filter);
  const filtered = filtering(filter);
  const characterOf = (modId: string) => knownMod(game, modId)?.character;
  // each mod with only the problems the filters keep; ignored ones show under Ignored only with no filter on
  const rows = (list ?? []).map((m) => {
    const all = shownProblems(ign, game, m);
    const kept = keptProblems(filter, words, m.name, characterOf(m.modId), all, (p) => tb(p.detail));
    // old copies of inis are one line for every mod together, not a row each
    const copies = excluded.has(m.modId) ? [] : kept.filter(isOldCopy);
    return { m, copies, shown: kept.filter((p) => !copies.includes(p)), hidden: filtered ? [] : ignoredProblems(ign, game, m) };
  });
  const withCopies = rows.filter((r) => r.copies.length).map((r) => ({ ...r.m, problems: r.copies }));
  // the mods on screen, with their problems cut to the shown ones, for Fix all and Ignore all
  const scoped = rows.filter((r) => r.shown.length).map((r) => ({ ...r.m, problems: r.shown }));
  // fixes made this session: on their mod's row, or a row of their own once the check no longer lists the mod
  const keepMade = (f: MadeFix) => isLintFix(f) && filter.state !== "open" && showsSeverity(filter, fixSeverity(f));
  const madeRows = madeFixesIn(game)
    .map((x) => ({ modId: x.modId, fixes: x.fixes.filter(keepMade) }))
    .filter((x) => x.fixes.length && !rows.some((r) => r.m.modId === x.modId && r.shown.length)
      && textMatches(words, [x.fixes[0]!.name, characterOf(x.modId), ...x.fixes.map((f) => f.label)]));
  const listed = rows.filter((r) => r.shown.length)
    .sort((a, b) => rank(a.shown[0]!.severity) - rank(b.shown[0]!.severity) || Number(b.m.enabled) - Number(a.m.enabled));
  const ignored = rows.filter((r) => r.hidden.length);
  const total = rows.reduce((s, r) => s + r.shown.length + r.copies.length, 0);
  // warnings alone (a texture the .ini names but the mod doesn't ship) rarely show in game: folded away, not counted
  const brokenRows = listed.filter((r) => r.shown.some((p) => p.severity === "bad"));
  const warnRows = listed.filter((r) => !brokenRows.includes(r));
  // mods that are off don't count, the same as in the red count on Mods (problems.ts badgeKeys). A 0 beside rows of them
  // would say there are none, so it shows only when nothing is listed
  const badCount = brokenRows.reduce((s, r) => s + (r.m.enabled ? r.shown.filter((p) => p.severity === "bad").length : 0), 0);
  const auto = list ? autoFixes(scoped, ign, game, excluded).length : 0;

  return (
    <Panel id="problems" title={t("Problems")} icon="warn" className="tp tp-problems" count={badCount || (list && !listed.length) ? badCount : undefined}
      actions={<>
        {auto > 1 && (
          <Button size="sm" icon="wand" busy={busy === "all"} progress={fixed} disabled={!!busy} title={t("Make all {n} fixes that need no choice, as one step you can undo", { n: auto })}
            onClick={() => void run("all", () => fixAll(game, scoped, ign, (done, of) => { if (live.current) setFixed(done / of); }))}>{t("Fix all")}</Button>
        )}
        {total > 0 && (
          <Button size="sm" variant="ghost" icon="hide" disabled={!!busy} title={t("Hide everything listed here. It stops counting on Mods and moves to Ignored")}
            onClick={() => ignoreAll(game, rows.map((r) => ({ ...r.m, problems: [...r.shown, ...r.copies] })))}>{t("Ignore all")}</Button>
        )}
        <Button size="sm" variant="ghost" icon="refresh" busy={checking} progress={checked} onClick={check} disabled={!list && !error} title={t("Look for problems in every mod again")}>{t("Check again")}</Button>
      </>}>
      <LooseFixNote game={game} ready={!!list} />
      {list && <OldCopies game={game} mods={withCopies} filter={filter} busy={busy} run={run} />}
      {error && list && (
        <p className="hint tp-error">{t("Couldn't check the mods again: {error}. This list is from the last check.", { error })}</p>
      )}
      {!list && error ? (
        <Empty icon="warn" title={t("Couldn't check the mods")} actions={<Button icon="refresh" busy={checking} progress={checked} onClick={check}>{t("Try again")}</Button>}>{error}</Empty>
      ) : !list ? (
        <Waiting what={t("Checking mods for problems")} className="tp-loading"><Skeleton h="2.6rem" /><Skeleton h="2.6rem" /></Waiting>
      ) : brokenRows.length === 0 && filtered ? (
        !warnRows.length && !madeRows.length && !withCopies.length && <p className="tp-none muted">{t("Nothing here matches the search and filters.")}</p>
      ) : brokenRows.length === 0 && withCopies.length && !warnRows.length ? null : brokenRows.length === 0 ? (
        <p className="tp-none muted">{warnRows.length ? t("Nothing broken. Only warnings, below.") : ignored.length ? t("Nothing else to fix. The problems you ignored are below.") : t("No problems found.")}</p>
      ) : (
        <ul className="tp-list tp-problem-list">
          {brokenRows.map(({ m, shown }) => (
            <ModRow key={m.modId} game={game} m={m} shown={shown} busy={busy} run={run} made={keepMade} />
          ))}
        </ul>
      )}
      {list && madeRows.length > 0 && (
        <ul className="tp-list tp-problem-list tp-made-list" aria-label={t("Fixed")}>
          {madeRows.map((x) => (
            <li key={x.modId} className="tp-problem">
              <div className="tp-problem-h row"><ModLink game={game} modId={x.modId} name={x.fixes[0]!.name} className="grow" /></div>
              <ul className="tp-problem-items"><MadeFixes game={game} modId={x.modId} only={keepMade} /></ul>
            </li>
          ))}
        </ul>
      )}
      {list && warnRows.length > 0 && (
        // open from the start when gachamod can fix one of them (the ORFix call), so the button isn't hidden
        <details className="tp-ignored" open={filtered || warnRows.some((r) => r.shown.some((p) => p.fix))}>
          <summary className="hint">{t("Warnings ({n})", { n: warnRows.reduce((s, r) => s + r.shown.length, 0) })}</summary>
          <ul className="tp-list tp-problem-list">
            {warnRows.map(({ m, shown }) => (
              <ModRow key={m.modId} game={game} m={m} shown={shown} busy={busy} run={run} made={keepMade} />
            ))}
          </ul>
        </details>
      )}
      {ignored.length > 0 && (
        <details className="tp-ignored">
          <summary className="hint">{t("Ignored ({n})", { n: ignored.reduce((s, r) => s + r.hidden.length, 0) })}</summary>
          <ul className="tp-list">
            {ignored.map(({ m, hidden }) => (
              <li key={m.modId} className="tp-ignored-mod row">
                <ModLink game={game} modId={m.modId} name={m.name} className="grow" />
                <span className="hint">{tn(hidden.length, "{n} problem", "{n} problems")}</span>
                <Button size="sm" variant="ghost" icon="eye" title={t("List these problems again")} onClick={() => unignore(game, m)}>{t("Show again")}</Button>
              </li>
            ))}
          </ul>
        </details>
      )}
    </Panel>
  );
}

function ModRow({ game, m, shown, busy, run, made }: {
  game: GameId; m: ModProblems; shown: Problem[]; busy: string | null; run: (key: string, job: () => Promise<unknown>) => Promise<void>;
  made: (f: MadeFix) => boolean;
}) {
  const download = needsDownload(shown);
  const broken = shown.some((p) => p.severity === "bad");
  // once the download is in the queue, the button says what it's doing instead of offering it again
  const step = useQueueStep(game, download && m.source ? m.source.modId : 0);
  const q = step && updateInQueue(step);
  return (
    <li className="tp-problem">
      <div className="tp-problem-h row">
        <ModLink game={game} modId={m.modId} name={m.name} className="grow" />
        {!m.enabled && <Badge tone="muted" title={t("This mod is off, so the problems don't count on Mods")}>{t("Off")}</Badge>}
        {download && (q
          ? <Button size="sm" variant="ghost" icon={q.icon} title={q.title} onClick={q.run}>{q.label}</Button>
          : m.source
          ? <Button size="sm" variant={broken ? undefined : "ghost"} icon="install" busy={busy === `dl${m.modId}`} disabled={!!busy}
              title={t("Download this mod from GameBanana again, which can bring back a missing file. The mod's settings stay")}
              onClick={() => void run(`dl${m.modId}`, () => downloadAgain(game, m, shown))}>{busy === `dl${m.modId}` ? t("Finding file") : t("Download again")}</Button>
          : <Button size="sm" variant="ghost" icon="search" title={t("This mod isn't linked to GameBanana. Search for it there by name")}
              onClick={() => findOnline(m)}>{t("Find on GameBanana")}</Button>)}
        <Button size="sm" variant="ghost" icon="hide" disabled={!!busy} title={t("Stop listing these problems. They stop counting on Mods and move to Ignored")}
          onClick={() => ignore(game, m, shown)}>{t("Ignore")}</Button>
      </div>
      <ul className="tp-problem-items">
        {shown.map((p, i) => (
          <li key={`${p.kind}-${p.ini}-${i}`} className="tp-problem-item row">
            <Badge tone={severityTone(p.severity)} title={severityHint(p.severity)}>{severityLabel(p.severity)}</Badge>
            <span className="grow tp-problem-t">{tb(p.detail)}</span>
            {p.fix && <FixButton game={game} m={m} fix={p.fix} busyKey={`fx${m.modId}${i}`} busy={busy} run={run} />}
          </li>
        ))}
        <MadeFixes game={game} modId={m.modId} only={made} />
      </ul>
    </li>
  );
}
