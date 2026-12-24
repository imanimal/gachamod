// The Fixes panel on Mods' Problems tab (library/Problems.tsx): which installed mods a game update broke, one click to
// fix the ones whose fix was checked, a quieter "Possible fix" on each one whose fix nobody checked (Undo stays on its
// row after), the fixers gachamod takes its data from, and new fixers posted on GameBanana, with the ones dismissed listed
// under Dismissed fixers. The Muted and Dismissed fixers lists carry their ids ("fixes-muted", "fixes-dismissed"), so a
// route to the tab with that section opens them; Undo toasts link there (library/problemsPlace.ts). The tab's search and
// filters (modtools/problemFilter.ts) narrow the rows, and Attempt fix then takes only the rows shown. Owner: FIXES
// area.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { errorText, fixes, shell, type FixInfo, type FixerFile, type GameId, type ModHealthRow } from "../../lib/api";
import { autoMutePref, downloadNewestFixer, fixLabel, fixMods, fixWarningsPref, fixerName, checkHealth, isDeadEnd, madeFixesNow, onlyWrong, possibleFixNote, reloadHealth, removeFixer, stopWaiting, takeBackNote, triedNote, useCheckingHealth, useFixerBusy, useFixerFiles, useHealthError, useHealthRows, useMadeFixes } from "../../lib/fixes";
import { useHolds } from "../../lib/holds";
import { gameTools, gbToolId, type GbTool } from "../../lib/gamebanana";
import { openGbTool } from "../browse/state";
import { jsonPref } from "../../lib/prefs";
import { useGames } from "../../lib/store";
import { Badge, Button, Checkbox, Panel, Skeleton, Waiting, formatBytes, timeAgo } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { muteDeadEnds, unmute, unmuteTurnsOn } from "./deadEnds";
import { problemsPlace } from "../library/problemsPlace";
import { useExcluded } from "../library/noAutoFix";
import "../modtools/modtools.css";
import { ModLink } from "../modtools/ModLink";
import { MadeFixes } from "./MadeFixes";
import { knownMod } from "../library/menus";
import { getUpdate, updateInQueue, useUpdating } from "../library/actions";
import { useQueueStep } from "../browse/cardQueue";
import { filtering, filterWords, showsPanel, textMatches, useProblemFilter } from "../modtools/problemFilter";
import { sentences, stops, t, tb, tn } from "../../lib/i18n";
import { useProgress } from "../../lib/progress";

/** Words that make a GameBanana tool a fixer (docs/fixers.md). */
const FIXER = /fix|hash|remap|repair|update|convert/i;
/** Per game, the date (unix seconds) a tool must be newer than to count as new. Until the first Dismiss it's 30 days
 *  back from today; that Dismiss keeps it there, so what it dismissed stays under Dismissed fixers. */
const seenPref = jsonPref<Record<string, number>>("fixes.seenTools", {});
/** Per game, the GameBanana ids of the new fixers the user dismissed. */
const dismissedPref = jsonPref<Record<string, number[]>>("fixes.dismissedTools", {});

export function FixesPanel({ game }: { game: GameId }) {
  const rows = useHealthRows(game);
  // the first check failed: said in place of the list, with Try again, instead of loading forever
  const healthError = useHealthError(game);
  const [info, setInfo] = useState<FixInfo | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const fixerBusy = useFixerBusy();
  const waiting = fixerBusy.has("waiting");
  const checking = useCheckingHealth(game);
  const checkFill = useProgress(checking && "fixes_health");
  const fixFill = useProgress("fixes_apply");
  const warn = fixWarningsPref.use();
  const holds = useHolds(game);
  const excluded = useExcluded(game);
  const autoMute = autoMutePref.use();
  useMadeFixes();
  const filter = useProblemFilter();
  const live = useRef(true);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  useEffect(() => { let on = true; fixes.info(game).then((i) => { if (on) setInfo(i); }).catch(() => {}); return () => { on = false; }; }, [game]);

  const run = async (key: string, job: () => Promise<unknown>) => {
    setBusy(key);
    try { await job(); } finally { if (live.current) setBusy(null); }
  };
  // the rows the tab's search and filters keep: "Not fixed" leaves out the fixed ones, "Fixed" the rest
  const words = filterWords(filter);
  const filtered = filtering(filter);
  const hit = (r: ModHealthRow) => textMatches(words, [r.name, knownMod(game, r.modId)?.character, ...r.reasons]);
  const shownRows = (rows ?? []).filter((r) => hit(r) && (r.status === "fixed" ? filter.state !== "open" : filter.state !== "fixed"));
  // "partly" is a mod with a few old hashes: offered the same fix, never called or counted as broken
  const broken = shownRows.filter((r) => r.status === "broken" || r.status === "partly");
  const stuck = shownRows.filter((r) => r.status === "unfixable");
  // a mod fixed from its own row this session stays on that row with its Undo, instead of moving to Fixed
  const undoable = (r: ModHealthRow) => madeFixesNow(game, r.modId).some((m) => m.key === "health");
  const fixed = shownRows.filter((r) => r.status === "fixed" && !undoable(r));
  const kept = shownRows.filter((r) => r.status === "fixed" && undoable(r));
  // everything worth a first try whose fix was checked: hash swaps from reviewed data, and mods whose fixer was tested.
  // A possible fix (nobody checked it), a mod a fixer already failed on, one whose model changed, and one excluded from
  // automatic fixes are each tried from their own row
  const fixable = [...broken, ...stuck.filter((r) => r.tool && !r.tried && !r.needsAuthor)].filter((r) => (r.reviewed || r.auto) && !excluded.has(r.modId));
  const all = [...broken, ...stuck].sort((a, b) => Number(b.enabled) - Number(a.enabled) || a.name.localeCompare(b.name));
  // shared with the fix buttons everywhere else, so it stays right after leaving the tab and coming back
  const fixing = waiting || all.some((r) => fixerBusy.has(`mod:${r.modId}`));
  const quiet = all.filter((r) => holds[r.modId]);
  // dead ends (the model changed, no fixer, or the fixer already failed) get one line and one button, not a row each
  // (one whose author has a newer file isn't one: that file is the way out)
  const dead = all.filter((r) => isDeadEnd(r) && !quiet.includes(r) && !newerFile(game, r));
  const listed = [...all.filter((r) => !quiet.includes(r) && !dead.includes(r)), ...kept]
    .sort((a, b) => Number(b.enabled) - Number(a.enabled) || Number(a.status === "partly") - Number(b.status === "partly") || a.name.localeCompare(b.name));
  // no hash changes or fixers known for this game: nothing can be found broken, so there is nothing to list or check
  const noData = !!info && !info.pairs && !info.sources.length;

  if (!showsPanel(filter, "fixes")) return null;
  return (
    <Panel id="fixes" title={t("Fixes")} icon="wand" className="tp tp-fixes" count={rows && warn ? listed.filter((r) => r.status === "broken" || r.status === "unfixable").length : undefined}
      actions={<>
        {!noData && <Button size="sm" variant="ghost" icon={warn ? "bell" : "bell-off"}
          title={warn ? t("Stop warning about mods a game update broke. The mods don't change")
            : t("Warn again about mods a game update broke")}
          onClick={() => void fixWarningsPref.set(!warn, warn ? t("Muted the broken mod warnings") : t("Showing the broken mod warnings again"))}>{warn ? t("Mute warnings") : t("Unmute warnings")}</Button>}
        {waiting && (
          <Button size="sm" variant="ghost" onClick={stopWaiting}
            title={t("Carry on now with what the fixer changed so far")}>{t("Stop waiting")}</Button>
        )}
        {warn && !noData && fixable.length > 0 && (
          <Button size="sm" variant="primary" icon="wand" busy={fixing} progress={fixFill} disabled={!!busy}
            title={t("Updates these mods for the game update, or runs the fixer they need, where that fix was checked. Possible fixes stay on their own rows. Undo puts them back")}
            onClick={() => void fixMods(game, fixable.map((r) => r.modId), false)}>{fixing ? t("Fixing") : tn(fixable.length, "Attempt fix on {n} mod", "Attempt fix on {n} mods")}</Button>
        )}
        {warn && !noData && <Button size="sm" variant="ghost" icon="refresh" busy={checking} progress={checkFill} disabled={!!busy} title={t("Check every mod again")}
          onClick={() => void checkHealth(game)}>{checking ? t("Checking") : t("Check again")}</Button>}
      </>}>
      {noData ? (
        <p className="hint tp-intro">{t("gachamod has no hash fixes for this game, so it can't tell which mods a game update broke.")}</p>
      ) : !warn ? (
        <p className="tp-none muted">{t("Broken mod warnings are muted.")}</p>
      ) : (<>
      {!rows ? (
        healthError ? (
          <p className="hint row"><span>{t("Couldn't check the mods: {error}", { error: healthError })}</span>
            <Button size="sm" icon="refresh" busy={checking} progress={checkFill} onClick={() => void reloadHealth(game, true)} title={t("Check every mod again")}>{t("Try again")}</Button></p>
        ) : (
          <Waiting what={t("Checking mods against the game version")}>
            <div className="tp-loading"><Skeleton h="2.6rem" /><Skeleton h="2.6rem" /></div>
          </Waiting>
        )
      ) : listed.length === 0 && filtered ? (
        dead.length || fixed.length || quiet.length ? null : <p className="tp-none muted">{t("Nothing here matches the search and filters.")}</p>
      ) : listed.length === 0 ? (
        dead.length ? null : <p className="tp-none muted">{fixed.length ? tn(fixed.length, "No broken mods left. gachamod fixed {n} mod.", "No broken mods left. gachamod fixed {n} mods.") : t("No mods with outdated hashes found.")}</p>
      ) : (
        <ul className="tp-list tp-problem-list">
          {listed.map((r) => (r.status === "fixed" ? <FixedRow key={r.modId} game={game} r={r} /> : <HealthRow key={r.modId} game={game} r={r} busy={busy} run={run} />))}
        </ul>
      )}
      {rows && dead.length > 0 && (
        <div className="fx-dead">
          <div className="row">
            <span className="grow">{dead.length === 1 ? t("{mod} needs an update from the author", { mod: dead[0]!.name }) : tn(dead.length, "{n} mod needs an update from their author", "{n} mods need an update from their author")}</span>
            <Button size="sm" icon="bell-off" busy={busy === "mute"} disabled={!!busy}
              title={t("Turns them off and stops warning about them. Unmute turns them back on")}
              onClick={() => void run("mute", () => muteDeadEnds(game, dead))}>{dead.some((r) => r.enabled) ? t("Turn off and mute") : t("Mute")}</Button>
          </div>
          <Checkbox checked={autoMute} label={t("Always turn off and mute mods that need their author")}
            title={t("Turns off mods that no fix here can repair, without asking. Undo turns them back on")}
            onChange={(v) => void autoMutePref.set(v, v ? t("Turning off mods that need their author") : t("Listing mods that need their author again"))} />
          <details className="tp-ignored">
            <summary className="hint">{t("Show them")}</summary>
            <ul className="tp-list">
              {dead.map((r) => <DeadRow key={r.modId} game={game} r={r} busy={busy} run={run} />)}
            </ul>
          </details>
        </div>
      )}
      {quiet.length > 0 && (
        <details className="tp-ignored" id="fixes-muted">
          <summary className="hint">{t("Muted ({n})", { n: quiet.length })}</summary>
          <ul className="tp-list">
            {quiet.map((r) => {
              const on = unmuteTurnsOn(holds[r.modId], r);
              return (
                <li key={r.modId} className="tp-ignored-mod row">
                  <ModLink game={game} modId={r.modId} name={r.name} className="grow" />
                  {!r.enabled && <Badge tone="muted" title={t("This mod is off")}>{t("Off")}</Badge>}
                  <span className="hint">{holds[r.modId]?.kind === "update" ? t("Until it's updated") : t("Ignored")}</span>
                  <Button size="sm" variant="ghost" icon="bell" busy={busy === `unmute:${r.modId}`} disabled={!!busy}
                    title={on ? t("Turn this mod back on and warn about it again") : t("Warn about this mod again. It stays on or off as it is")}
                    onClick={() => void run(`unmute:${r.modId}`, () => unmute(game, r))}>{on ? t("Turn on and unmute") : t("Unmute")}</Button>
                </li>
              );
            })}
          </ul>
        </details>
      )}
      {fixed.length > 0 && (
        <details className="tp-ignored" open={filter.state === "fixed" || undefined}>
          <summary className="hint">{t("Fixed ({n})", { n: fixed.length })}</summary>
          <ul className="tp-list">
            {fixed.map((r) => (
              <li key={r.modId} className="tp-ignored-mod row">
                <ModLink game={game} modId={r.modId} name={r.name} className="grow" />
              </li>
            ))}
          </ul>
        </details>
      )}
      </>)}
      {!filtered && <NewFixers game={game} />}
      {!filtered && info && info.sources.length > 0 && (
        <details className="tp-ignored fx-sources">
          <summary className="hint">{t("Where the fixes come from ({n})", { n: info.sources.length })}</summary>
          <ul className="tp-list">
            {info.sources.map((s) => (
              <li key={s.id} className="fx-source">
                <div className="row">
                  <span className="grow">{s.name}</span>
                  {s.checked && <span className="hint">{t("Checked {date}", { date: s.checked })}</span>}
                </div>
                <span className="hint">{stops([s.author, s.license && t("Licence: {licence}", { licence: s.license }), s.used && t("gachamod uses: {what}", { what: s.used })].filter((x): x is string => !!x))}</span>
                {s.reviewed && <span className="hint">{t("Checked: {how}", { how: s.reviewed })}</span>}
                {s.tested && <span className="hint">{t("Tested on a real mod: {how}", { how: s.tested })}</span>}
              </li>
            ))}
          </ul>
        </details>
      )}
      <DownloadedFixers game={game} />
    </Panel>
  );
}

/** The fixer programs gachamod downloaded for the game: what they are, how big, where they are, and a way to delete them. */
function DownloadedFixers({ game }: { game: GameId }) {
  const files = useFixerFiles(game);
  const busy = useFixerBusy();
  if (!files.length) return null;
  const open = (f: FixerFile) => shell.openPath(f.dir).catch((e) => toast(errorText(e), true));
  const total = files.reduce((n, f) => n + (f.size ?? 0), 0);
  return (
    <details className="tp-ignored fx-sources">
      <summary className="hint" title={t("Programs gachamod downloaded to fix mods. They only run when you choose a fix")}>{t("Downloaded fixers ({n})", { n: files.length })}</summary>
      <p className="hint">{t("{size} on disk.", { size: formatBytes(total) })}</p>
      <ul className="tp-list">
        {files.map((f) => (
          <li key={f.fileId} className="fx-source">
            <div className="row">
              <span className="grow">{f.tool}</span>
              <Button size="sm" variant="ghost" icon="folder" title={t("Open the folder in File Explorer")} onClick={() => void open(f)}>{t("Open folder")}</Button>
              <Button size="sm" variant="ghost" icon="trash" busy={busy.has(`remove:${f.fileId}`)} title={t("Delete this fixer. It downloads again when a mod needs it")} onClick={() => void removeFixer(game, f)}>{t("Delete")}</Button>
            </div>
            <span className="hint">{stops([f.file, f.size ? formatBytes(f.size) : "", timeAgo(f.at)].filter(Boolean))}</span>
          </li>
        ))}
      </ul>
    </details>
  );
}

function HealthRow({ game, r, busy, run }: { game: GameId; r: ModHealthRow; busy: string | null; run: (key: string, job: () => Promise<unknown>) => Promise<void> }) {
  const fixerBusy = useFixerBusy();
  const swaps = r.status !== "unfixable";
  const can = swaps || !!r.tool;
  const fix = () => void run(r.modId, () => fixMods(game, [r.modId]));
  // nobody checked this fix: offered as a possible one, with the line that says so (not after a run that didn't help,
  // whose own line says what it did)
  const possible = !r.reviewed && !r.tried;
  const from = r.tool && (gbToolId(r.tool.url) !== null ? "GameBanana" : "GitHub");
  const note = triedNote(r);
  const [all, setAll] = useState(false);
  const toolTip = r.tool ? sentences([
    t("Gets {tool} from {source} and runs it on this mod.", { tool: r.tool.name, source: from || "" }),
    r.tried && t("It gets the fixer's newest version first."),
    r.needsAuthor && t("It may not help: the game changed the model, which a fixer can't redo."),
    t("A backup is kept and Undo puts it back"),
  ].filter((x): x is string => !!x)) : "";
  return (
    <li className="tp-problem">
      <div className="tp-problem-h row">
        <ModLink game={game} modId={r.modId} name={r.name} className="grow" />
        {!r.enabled && <Badge tone="muted" title={t("This mod is off")}>{t("Off")}</Badge>}
        {can && (
          <Button size="sm" variant={possible ? "ghost" : "secondary"} icon="wand" busy={busy === r.modId || fixerBusy.has(`mod:${r.modId}`)} disabled={!!busy}
            title={sentences([
              !swaps ? toolTip
                // the hashes are right and something beside them isn't (index counts, texture slots)
                : onlyWrong(r) ? takeBackNote()
                : r.swaps ? tn(r.swaps, "Swaps {n} outdated hash. A backup is kept and Undo puts it back", "Swaps {n} outdated hashes. A backup is kept and Undo puts it back")
                : t("Updates the mod's .ini for the game update. Undo puts the old one back"),
              possible && t("Nobody has checked this fix on a mod like this one yet."),
            ].filter((x): x is string => !!x))}
            onClick={fix}>{fixLabel(r, fixerBusy.has(`mod:${r.modId}`))}</Button>
        )}
      </div>
      <ul className="tp-problem-items">
        {(all ? r.reasons : r.reasons.slice(0, 4)).map((reason, i) => {
          // a model change is the first reason of a mod that has one
          const author = !r.tool || (r.needsAuthor && i === 0);
          // what gachamod got wrong itself comes first
          const mistake = !!r.wrong && i === 0;
          return (
            <li key={reason} className="tp-problem-item row">
              <Badge tone={r.status === "partly" ? "info" : swaps ? "warn" : "bad"}
                title={mistake ? takeBackNote() : swaps ? (r.swaps ? t("Click to swap in the new hashes") : t("Updates the mod's .ini for the game update. Undo puts the old one back"))
                  : author ? (can ? t("A fixer can't redo a changed model, so the mod needs an update from the author. Click to try the fixer anyway") : t("A fixer can't redo a changed model, so the mod needs an update from the author"))
                  : t("{tool} handles this kind of change. Click to get it and run it on this mod", { tool: r.tool!.name })}
                onClick={busy || !can || fixerBusy.has(`mod:${r.modId}`) ? undefined : fix}>
                {mistake ? t("Wrong fix") : swaps ? (r.swaps ? t("Outdated hashes") : t("Out of date")) : author ? t("Needs an update") : t("Needs {tool}", { tool: fixerName(r.tool!.name) })}
              </Badge>
              <span className="grow tp-problem-t">{tb(reason)}</span>
            </li>
          );
        })}
        {r.reasons.length > 4 && (
          <li><Button size="sm" variant="ghost" onClick={() => setAll(!all)}>{all ? t("Show fewer") : tn(r.reasons.length - 4, "Show {n} more", "Show {n} more")}</Button></li>
        )}
        {onlyWrong(r) && <li className="hint fx-possible">{takeBackNote()}</li>}
        <NewerFile game={game} r={r} />
        {possible && can && <li className="hint fx-possible">{possibleFixNote()}</li>}
        {note && <li className="hint tp-problem-tried">{stops([note], true)}</li>}
        <MadeFixes game={game} modId={r.modId} only={(m) => m.key === "health"} />
      </ul>
    </li>
  );
}

/** The mod when its author has put up a newer file than the one installed. */
const newerFile = (game: GameId, r: ModHealthRow) => { const m = knownMod(game, r.modId); return m?.updateAvailable && m.source ? m : null; };

/** The way to that file, in front of any fix: authors bring the new hashes along with everything else an update changed. */
function NewerFile({ game, r }: { game: GameId; r: ModHealthRow }) {
  const mod = newerFile(game, r);
  const step = useQueueStep(game, mod?.source?.modId ?? 0);
  const finding = useUpdating(r.modId);
  if (!mod) return null;
  const q = step && updateInQueue(step);
  return (
    <li className="tp-problem-item row">
      <span className="grow tp-problem-t">{t("The author has a newer file, which most likely fixes this.")}</span>
      {q ? <Button size="sm" icon={q.icon} onClick={q.run} title={q.title}>{q.label}</Button>
        : <Button size="sm" variant="primary" icon="update" busy={finding} onClick={() => void getUpdate(game, mod)}
            title={t("Download the newest version from GameBanana")}>{finding ? t("Finding file") : t("Update")}</Button>}
    </li>
  );
}

/** A mod fixed from its own row this session: it keeps its place, with the Undo. */
function FixedRow({ game, r }: { game: GameId; r: ModHealthRow }) {
  return (
    <li className="tp-problem">
      <div className="tp-problem-h row">
        <ModLink game={game} modId={r.modId} name={r.name} className="grow" />
        {!r.enabled && <Badge tone="muted" title={t("This mod is off")}>{t("Off")}</Badge>}
      </div>
      <ul className="tp-problem-items">
        <MadeFixes game={game} modId={r.modId} only={(m) => m.key === "health"} />
      </ul>
    </li>
  );
}

/** One line for a dead end: its name, why, and a retry (a newer fixer may help). */
function DeadRow({ game, r, busy, run }: { game: GameId; r: ModHealthRow; busy: string | null; run: (key: string, job: () => Promise<unknown>) => Promise<void> }) {
  const fixerBusy = useFixerBusy();
  const why = r.needsAuthor ? r.reasons[0] : triedNote(r) ?? r.reasons[0];
  return (
    <li className="tp-ignored-mod row">
      <ModLink game={game} modId={r.modId} name={r.name} />
      <span className="hint grow" title={stops(r.reasons.map((x) => tb(x)))}>{why && tb(why)}</span>
      {!r.enabled && <Badge tone="muted" title={t("This mod is off")}>{t("Off")}</Badge>}
      {r.tool && (
        <Button size="sm" variant="ghost" icon="wand" busy={busy === r.modId || fixerBusy.has(`mod:${r.modId}`)} disabled={!!busy}
          title={t("Gets the newest {tool} and runs it on this mod. It may not help. A backup is kept and Undo puts it back", { tool: r.tool.name })}
          onClick={() => void run(r.modId, () => fixMods(game, [r.modId]))}>{fixLabel(r, fixerBusy.has(`mod:${r.modId}`))}</Button>
      )}
    </li>
  );
}

/** New fixer tools for the game on GameBanana, until dismissed, then under Dismissed fixers, where Show as new puts one
 *  back. */
function NewFixers({ game }: { game: GameId }) {
  const seen = seenPref.use();
  const dismissedAll = dismissedPref.use();
  const gbId = useGames().find((g) => g.id === game)?.gamebananaId ?? null;
  const [tools, setTools] = useState<GbTool[] | null>(null);
  useEffect(() => {
    if (!gbId) { setTools(null); return; }
    let live = true;
    gameTools(gbId).then((list) => { if (live) setTools(list.filter((x) => FIXER.test(x.name))); }).catch(() => { if (live) setTools(null); });
    return () => { live = false; };
  }, [gbId]);
  if (!tools) return null;
  // until the first Dismiss, only the last 30 days count as new
  const since = seen[game] ?? Math.floor(Date.now() / 1000) - 30 * 86_400;
  const gone = dismissedAll[game] ?? [];
  const recent = tools.filter((x) => x.added > since);
  const fresh = recent.filter((x) => !gone.includes(x.id));
  const dismissed = recent.filter((x) => gone.includes(x.id));
  if (!fresh.length && !dismissed.length) return null;
  const dismiss = () => {
    if (seen[game] === undefined) void seenPref.set({ ...seen, [game]: since });
    void dismissedPref.set({ ...dismissedAll, [game]: [...gone, ...fresh.map((x) => x.id)] }, t("Dismissed the new fixers"), true, undefined,
      problemsPlace("fixes-dismissed", t("Dismissed fixers")));
  };
  const showAsNew = (tool: GbTool) => void dismissedPref.set({ ...dismissedAll, [game]: gone.filter((id) => id !== tool.id) },
    t("Showing {tool} as new again", { tool: tool.name }), undefined, t("Showing the fixer as new again"));
  return (<>
    {fresh.length > 0 && (
      <div className="fx-new" role="status">
        <div className="row">
          <strong className="grow">{fresh.length === 1 ? t("A new fixer on GameBanana") : tn(fresh.length, "{n} new fixer on GameBanana", "{n} new fixers on GameBanana")}</strong>
          <Button size="sm" variant="ghost" icon="check" onClick={dismiss} title={t("Stop listing these here. They move to Dismissed fixers, and newer ones still show up")}>{t("Dismiss")}</Button>
        </div>
        <ul className="tp-list">
          {fresh.slice(0, 6).map((tool) => <FixerRow key={tool.id} game={game} tool={tool} />)}
        </ul>
      </div>
    )}
    {dismissed.length > 0 && (
      <details className="tp-ignored" id="fixes-dismissed">
        <summary className="hint">{t("Dismissed fixers ({n})", { n: dismissed.length })}</summary>
        <ul className="tp-list">
          {dismissed.map((tool) => (
            <FixerRow key={tool.id} game={game} tool={tool}>
              <Button size="sm" variant="ghost" icon="eye" title={t("List it with the new fixers again")} onClick={() => showAsNew(tool)}>{t("Show as new")}</Button>
            </FixerRow>
          ))}
        </ul>
      </details>
    )}
  </>);
}

/** A fixer on GameBanana: its page, who posted it and when, a download, and `children` after. */
function FixerRow({ game, tool, children }: { game: GameId; tool: GbTool; children?: ReactNode }) {
  return (
    <li className="row fx-new-item">
      <button type="button" className="tp-link grow" title={t("Open the page")} onClick={() => openGbTool(tool.id)}>{tool.name}</button>
      <span className="hint">{[tool.submitter, timeAgo(tool.added)].filter(Boolean).join(", ")}</span>
      <GetFixer game={game} toolId={tool.id} />
      {children}
    </li>
  );
}

/** Download a fixer's newest file in one click. */
function GetFixer({ game, toolId }: { game: GameId; toolId: number }) {
  const have = useFixerFiles(game).filter((f) => f.toolId === toolId);
  const busy = useFixerBusy();
  if (have.length) return <span className="hint">{t("Downloaded")}</span>;
  return (
    <Button size="sm" icon="downloads" busy={busy.has(`tool:${toolId}`)} title={t("Download the newest file into gachamod's fixers folder")}
      onClick={() => void downloadNewestFixer(game, toolId)}>{t("Download")}</Button>
  );
}
