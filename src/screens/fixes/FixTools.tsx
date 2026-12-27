// Tools in Mods > Problems, in the drawer: the fixers (new ones on GameBanana, the downloaded ones, and where every fix comes
// from), what happens with mods a game update broke, and toggles that only work while their character is on screen. The
// Dismissed fixers list opens for a route with section "fixes-dismissed" (library/problemsPlace.ts). Owner: FIXES area.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { errorText, fixes, modKeys, shell, type FixInfo, type FixerFile, type GameId, type ModSkip } from "../../lib/api";
import { aiShown, askAi, useAiShow } from "../../lib/ai";
import { autoMutePref, downloadNewestFixer, fixWarningsPref, fixerName, removeFixer, useFixerBusy, useFixerFiles } from "../../lib/fixes";
import { gameTools, type GbTool } from "../../lib/gamebanana";
import { stops, t, tb, tn } from "../../lib/i18n";
import { oxford } from "../../lib/notes";
import { jsonPref } from "../../lib/prefs";
import { useProgress } from "../../lib/progress";
import { useGames } from "../../lib/store";
import { Button, Drawer, Panel, Toggle, formatBytes, timeAgo } from "../../ui/kit";
import { keysChanged, recordBackups, recordEdit } from "../../ui/KeyEditor";
import { toast } from "../../ui/toast";
import { openGbTool } from "../browse/state";
import { problemsPlace } from "../library/problemsPlace";
import { ModLink } from "../modtools/ModLink";
import { FixerCredit, FixerSupport, openFixerPage } from "../tools/FixerCredit";
import { gatedList } from "./data";

/** Words that make a GameBanana tool a fixer (docs/fixers.md). */
const FIXER = /fix|hash|remap|repair|update|convert/i;
/** Per game, the date (unix seconds) a tool must be newer than to count as new. Until the first Dismiss it's 30 days
 *  back from today; that Dismiss keeps it there, so what it dismissed stays under Dismissed fixers. */
const seenPref = jsonPref<Record<string, number>>("fixes.seenTools", {});
/** Per game, the GameBanana ids of the new fixers the user dismissed. */
const dismissedPref = jsonPref<Record<string, number[]>>("fixes.dismissedTools", {});

export function FixTools({ game, dismissed, onClose }: { game: GameId; dismissed: boolean; onClose: () => void }) {
  return (
    <Drawer className="fix-drawer" width="min(38rem, 92vw)" title={t("Fixers and toggles")} onClose={onClose}>
      <div className="fix-body">
        <Updates game={game} />
        <Fixers game={game} dismissed={dismissed} />
        <Gated game={game} />
      </div>
    </Drawer>
  );
}

/** What happens with mods a game update broke. */
function Updates({ game }: { game: GameId }) {
  const warn = fixWarningsPref.use(), auto = autoMutePref.use();
  const info = useInfo(game);
  return (
    <Panel title={t("Game updates")} icon="refresh" className="tp">
      {info && !info.pairs && !info.sources.length && <p className="hint tp-intro">{t("gachamod has no hash fixes for this game, so it can't tell which mods a game update broke.")}</p>}
      <div className="fix-switches">
        <Toggle checked={warn} label={t("Warn about mods a game update broke")} title={t("Off hides them here and takes the marks off the mods. The mods don't change")}
          onChange={(v) => void fixWarningsPref.set(v, v ? t("Showing the broken mod warnings again") : t("Muted the broken mod warnings"))} />
        <Toggle checked={auto} label={t("Always turn off mods that need their author")} title={t("Turns off mods that no fix here can repair, without asking, and waits for an update. Undo turns them back on")}
          onChange={(v) => void autoMutePref.set(v, v ? t("Turning off mods that need their author") : t("Listing mods that need their author again"))} />
      </div>
    </Panel>
  );
}

function useInfo(game: GameId): FixInfo | null {
  const [info, setInfo] = useState<FixInfo | null>(null);
  useEffect(() => { let on = true; fixes.info(game).then((i) => { if (on) setInfo(i); }).catch(() => {}); return () => { on = false; }; }, [game]);
  return info;
}

function Fixers({ game, dismissed }: { game: GameId; dismissed: boolean }) {
  const info = useInfo(game);
  return (
    <Panel title={t("Fixers")} icon="wand" className="tp fix-fixers" id="fixers">
      {info?.fixer && (
        <div className="fx-own">
          <span className="hint">{t("A mod looks broken and isn't listed here? Right-click the mod, then Show more › Run {tool}. A backup is kept.", { tool: fixerName(info.fixer.name) })}</span>
          <FixerCredit tool={info.fixer} />
        </div>
      )}
      <NewFixers game={game} open={dismissed} />
      <DownloadedFixers game={game} />
      {info && info.sources.length > 0 && (
        <details className="tp-ignored fx-sources">
          <summary className="hint">{t("Where the fixes come from ({n})", { n: info.sources.length })}</summary>
          <ul className="tp-list">
            {info.sources.map((s) => (
              <li key={s.id} className="fx-source">
                <div className="row">
                  <button type="button" className="tp-link grow" title={t("Open the page")} onClick={() => openFixerPage(s.url)}>{s.name}</button>
                  <FixerSupport by={s.author} support={s.support} />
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
    </Panel>
  );
}

/** Skipped mods grouped by why, so one reason is said once. */
function byReason(list: ModSkip[]): Array<[string, string[]]> {
  const m = new Map<string, string[]>();
  for (const s of list) m.set(s.reason, [...(m.get(s.reason) ?? []), s.name]);
  return [...m];
}
/** "Couldn't read it" -> "couldn't read it", for a reason after a colon. */
const lowerFirst = (s: string) => s.charAt(0).toLowerCase() + s.slice(1);

/** Toggles that only work while their character is on screen, which ends most shared keys: for every mod at once, and out
 *  of one that misbehaves. */
function Gated({ game }: { game: GameId }) {
  const gated = gatedList.use(game).list;
  const changing = useProgress("keys_on_screen_all");
  const [busy, setBusy] = useState<string | null>(null);
  const [skipped, setSkipped] = useState<ModSkip[]>([]);
  const live = useRef(true);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  useAiShow();
  const all = async (on: boolean) => {
    setBusy(on ? "on" : "off");
    try {
      const r = await modKeys.onScreenAll(game, on);
      const n = r.changed.length;
      if (n) {
        recordBackups(on ? tn(n, "Toggles of {n} mod work only while on screen", "Toggles of {n} mods work only while on screen")
          : tn(n, "Toggles of {n} mod work any time again", "Toggles of {n} mods work any time again"), r.changed.map((c) => ({ game, modId: c.modId, backup: c.backup })));
        r.changed.forEach((c) => keysChanged(game, c.modId));
      } else if (on && r.skipped.length) toast(tn(r.skipped.length, "Couldn't change {n} mod. Why is listed below", "Couldn't change {n} mods. Why is listed below"), true);
      else toast(on ? t("Every mod with toggles already works this way") : t("No mod has the on-screen check"));
      if (live.current) setSkipped(on ? r.skipped : []);
    } catch (e) { toast(errorText(e), true); } finally { if (live.current) setBusy(null); }
  };
  const takeOut = async (modId: string) => {
    setBusy(modId);
    try { recordEdit(game, modId, await modKeys.onScreen(game, modId, false), t("Nothing to take out"), t("Took the on-screen check out of the mod")); }
    catch (e) { toast(errorText(e), true); } finally { if (live.current) setBusy(null); }
  };
  return (
    <Panel title={t("Toggle keys")} icon="keyboard" className="tp">
      <p className="hint tp-intro">{t("Two mods on the same key both switch. With the on-screen check, a mod's keys only work while the character is on screen.")}</p>
      <div className="row fix-wrap">
        <Button size="sm" icon="keyboard" busy={busy === "on"} progress={changing} disabled={!!busy && busy !== "on"} title={t("Make every mod's toggles work only while the character is on screen")}
          onClick={() => void all(true)}>{t("Limit all toggles to on screen")}</Button>
        <Button size="sm" variant="ghost" busy={busy === "off"} progress={changing} disabled={!!busy && busy !== "off"} title={t("Let every mod's toggles work any time again")}
          onClick={() => void all(false)}>{t("Remove on-screen check from all")}</Button>
      </div>
      {!!gated?.length && (
        <details className="tp-ignored">
          <summary className="hint" title={t("Take the check out of a mod whose toggles stop working in game")}>{t("Mods with the on-screen check")} ({gated.length})</summary>
          <ul className="tp-list">
            {gated.map((g) => (
              <li key={g.modId} className="row">
                <span className="grow fix-gated">
                  <ModLink game={game} modId={g.modId} name={g.name} />
                  <span className="hint">{[g.character, g.partial ? t("some of the files") : null, g.enabled ? null : t("turned off")].filter(Boolean).join(", ")}</span>
                </span>
                <Button size="sm" variant="ghost" icon="undo" busy={busy === g.modId} disabled={!!busy && busy !== g.modId}
                  title={t("Take the check out of {name}, so the toggles work any time again. Undo puts it back", { name: g.name })} onClick={() => void takeOut(g.modId)}>{t("Take it out")}</Button>
              </li>
            ))}
          </ul>
        </details>
      )}
      {skipped.length > 0 && (
        <div className="fix-skipped">
          <p className="hint">{tn(skipped.length, "{n} mod stayed as it was:", "{n} mods stayed as they were:")}</p>
          <ul className="hint">{byReason(skipped).map(([reason, names]) => <li key={reason}>{t("{names}: {reason}", { names: oxford(names, 12), reason: lowerFirst(tb(reason)) })}</li>)}</ul>
          {aiShown("useful") && (
            <Button size="sm" variant="ghost" icon="ai" title={t("Ask the AI helper which part of these mods draws the character, then apply the answer. Takes a strong chatbot, like the newest Claude Opus")}
              onClick={() => askAi({ kind: "keys-offscreen", game, modIds: skipped.slice(0, 8).map((s) => s.modId) })}>{t("Ask the AI helper")}</Button>
          )}
        </div>
      )}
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

/** New fixer tools for the game on GameBanana, until dismissed, then under Dismissed fixers, where Show as new puts one
 *  back. `open`: unfold those. */
function NewFixers({ game, open }: { game: GameId; open: boolean }) {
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
      <details className="tp-ignored" id="fixes-dismissed" open={open || undefined}>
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
