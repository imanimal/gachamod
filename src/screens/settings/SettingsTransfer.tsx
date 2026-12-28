// Settings export and import (a JSON file to move gachamod to another PC), and gachamod's own updates for the
// About and updates page. Owner: SETTINGS/AI area. Rust: commands/app.rs, gacha-core settings_file.rs and app_update.rs.
import { useEffect, useState } from "react";
import { oxford } from "../../lib/notes";
import { Button, Checkbox, Panel, Segmented, formatBytes, Hint } from "../../ui/kit";
import { Steps, type StepItem } from "../../ui/Steps";
import { toast } from "../../ui/toast";
import { appUpdate, dialogs, errorText, settingsFile, shell, type ImportSummary, type UpdateCheck } from "../../lib/api";
import { linkToast, record, undo } from "../../lib/history";
import { reloadPrefs } from "../../lib/prefs";
import { currentGame, go, refreshGames } from "../../lib/store";
import { applyGameTheme } from "../../lib/theme";
import { getTextSize, getZoom, setTextSize, setZoom } from "../../lib/zoom";
import { appUpdateModePref, type AppUpdateMode } from "./automatic";
import { sentences, t, tb, tn } from "../../lib/i18n";
import { gameName } from "../../lib/games";

// ── the window's own choices (kept in localStorage, not the database) ──

const isUiKey = (k: string) => k.startsWith("gm.theme.") || k.startsWith("gm.accent.") || k === "gm.scheme" || k.startsWith("gm.scheme.")
  || k === "gm.motion" || k.startsWith("gm.motion.") || k === "gm.layout" || k === "pm.textSize" || k === "gm.zoom" || k === "gm.onlyGame" || k === "gm.schemeMode" || k === "gm.intro" || k === "gm.introTint";

function readUi(): Record<string, string> {
  const out: Record<string, string> = {};
  try {
    for (let i = 0; i < localStorage.length; i++) {
      const k = localStorage.key(i);
      const v = k ? localStorage.getItem(k) : null;
      if (k && v !== null && isUiKey(k)) out[k] = v;
    }
  } catch { /* storage unavailable */ }
  return out;
}

/** Write the choices; `replace` also clears ours that the map doesn't have (an undo). */
function writeUi(ui: Record<string, string>, replace: boolean) {
  try {
    if (replace) for (const k of Object.keys(readUi())) if (!(k in ui)) localStorage.removeItem(k);
    for (const [k, v] of Object.entries(ui)) if (isUiKey(k)) localStorage.setItem(k, v);
  } catch { /* storage unavailable */ }
  applyGameTheme(currentGame());
  const px = Number(ui["pm.textSize"] ?? (replace ? 14 : getTextSize()));
  if (px && px !== getTextSize()) setTextSize(px);
  const zoom = Number(ui["gm.zoom"] ?? (replace ? 1 : getZoom()));
  if (zoom && zoom !== getZoom()) setZoom(zoom);
}

// ── export and import ──

// after the saved settings change: the games and every preference in use read them again
const refreshGamesSafe = () => Promise.all([refreshGames().catch(() => undefined), reloadPrefs()]).then(() => undefined);

export function TransferSection() {
  const [profiles, setProfiles] = useState(true);
  const [busy, setBusy] = useState<"export" | "import" | null>(null);

  const exportNow = async () => {
    try {
      const day = new Date().toISOString().slice(0, 10);
      const path = await dialogs.saveFile({ title: t("Export settings"), defaultPath: `gachamod settings ${day}.json`, extensions: ["json"] });
      if (!path) { if (!("__TAURI_INTERNALS__" in window)) toast(t("Saving files works in the app")); return; }
      setBusy("export");
      const r = await settingsFile.export(path, profiles, readUi());
      const games = tn(r.games, "{n} game", "{n} games");
      toast(profiles ? t("Exported settings for {games} and {profiles}", { games, profiles: tn(r.profiles, "{n} profile", "{n} profiles") }) : t("Exported settings for {games}", { games }), false,
        { label: t("Show"), run: () => { shell.revealPath(path).catch((e) => toast(errorText(e), true)); } });
    } catch (e) { toast(errorText(e), true); }
    finally { setBusy(null); }
  };

  // no question first: a backup is kept, and the toast's Undo puts the settings back
  const importNow = async () => {
    try {
      const path = (await dialogs.pickFiles({ title: t("Import settings"), extensions: ["json"] }))?.[0];
      if (!path) { if (!("__TAURI_INTERNALS__" in window)) toast(t("Opening files works in the app")); return; }
      setBusy("import");
      await apply(path);
    } catch (e) { toast(errorText(e), true); }
    finally { setBusy(null); }
  };

  const apply = async (path: string) => {
    const was = readUi();
    const r = await settingsFile.import(path, was);
    writeUi(r.ui, false);
    await refreshGamesSafe();
    const changes = changeLines(r, Object.entries(r.ui).some(([k, v]) => isUiKey(k) && was[k] !== v));
    // counts in the toast; what changed, the paths and the mods by name behind its expand
    const notes: string[] = [];
    if (r.skippedPaths.length) notes.push(tn(r.skippedPaths.length, "Skipped {n} file or folder not on this PC.", "Skipped {n} files or folders not on this PC."));
    if (r.missingMods) notes.push(tn(r.missingMods, "{n} mod in the profiles isn't on this PC.", "{n} mods in the profiles aren't on this PC."));
    const detail = importDetail(r, changes);
    if (!changes.length) { toast(sentences([t("Nothing changes: your settings already match the file."), ...notes]), false, undefined, undefined, { detail }); return; }
    let backup = r.backup;
    const entry = record({
      label: t("Imported settings"),
      undo: async () => { writeUi(await settingsFile.undo(backup), true); await refreshGamesSafe(); },
      redo: async () => { const again = await settingsFile.import(path, readUi()); backup = again.backup; writeUi(again.ui, false); await refreshGamesSafe(); },
    }, true);
    const id: number = toast(sentences([t("Imported settings."), ...notes]), false, { label: t("Undo import"), run: () => undo(entry, id).then(() => {}) },
      { label: t("View backups"), run: () => go({ view: "settings", section: "disk-backups" }) }, { detail });
    linkToast(entry, id);
  };

  return (
    <Panel title={t("Back up or move your settings")} icon="export" id="transfer">
      <div className="row">
        <Button icon="export" busy={busy === "export"} disabled={busy === "import"} onClick={() => void exportNow()} title={t("Save a .json file with your settings")}>{t("Export settings")}</Button>
        <Button icon="import" busy={busy === "import"} disabled={busy === "export"} onClick={() => void importNow()} title={t("Apply a settings file. Undo puts your current settings back")}>{t("Import settings")}</Button>
        <Checkbox checked={profiles} onChange={setProfiles} label={t("Include profiles")} />
      </div>
    </Panel>
  );
}

/** What an import changed, one line each. `ui`: the file's theme picks, colours or text size differ from the ones here. */
function changeLines(plan: ImportSummary, ui: boolean): string[] {
  const lines: string[] = [];
  if (plan.settings) lines.push(tn(plan.settings, "{n} setting changes", "{n} settings change"));
  if (plan.games.length) lines.push(t("Folders or options change for {games}", { games: oxford(plan.games.map((name) => gameName({ name })), 20) }));
  if (plan.newProfiles.length) lines.push(t("New profiles: {profiles}", { profiles: plan.newProfiles.join(", ") }));
  if (plan.replacedProfiles.length) lines.push(t("Profiles that get the file's mods and values: {profiles}. Switch to one to apply it", { profiles: plan.replacedProfiles.join(", ") }));
  if (ui) lines.push(t("Themes, colours, and text size follow the file"));
  return lines;
}

/** The import toast's detail: what changed, the mods the profiles name that aren't here, and the paths skipped. */
function importDetail(plan: ImportSummary, changes: string[]): string | undefined {
  const lines = [...changes];
  if (plan.missingMods > 0) lines.push(tn(plan.missingMods, "The file's profiles name {mods}, which isn't on this PC. Profiles get the rest.", "The file's profiles name {mods}, which aren't on this PC. Profiles get the rest.",
    { mods: plan.missingNames?.length ? oxford(plan.missingNames, 20) : tn(plan.missingMods, "{n} mod", "{n} mods") }));
  if (plan.skippedPaths.length) lines.push(t("Not on this PC, so skipped:"), ...plan.skippedPaths.map(tb));
  return lines.length ? lines.join("\n") : undefined;
}

// ── updates (the "gachamod updates" panel on About and updates) ──

const UPDATE_MODES: Array<{ value: AppUpdateMode; label: string; title: string }> = [
  { value: "1", label: t("Install"), title: t("Download updates in the background and install them when you close gachamod") },
  { value: "tell", label: t("Only tell me"), title: t("Say when an update is out and download nothing until you pick Update now") },
  { value: "0", label: t("Off"), title: t("Never look by itself. Use Check now") },
];
const MODE_SAID: Record<AppUpdateMode, string> = {
  "1": t("Updating gachamod automatically"),
  tell: t("gachamod tells you about new versions without installing them"),
  "0": t("Stopped looking for gachamod updates"),
};

export function UpdateRow() {
  const mode = appUpdateModePref.use();
  const auto = mode === "1";
  const [state, setState] = useState<UpdateCheck | null>(null);
  const [checking, setChecking] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState<{ done: number; total: number | null } | null>(null);

  // what a background check found, and its download while it runs
  useEffect(() => {
    appUpdate.status().then(setState).catch(() => {});
    const offs = [
      appUpdate.onProgress(setProgress),
      appUpdate.onReady(() => { setProgress(null); appUpdate.status().then(setState).catch(() => {}); }),
    ];
    return () => offs.forEach((o) => void o.then((f) => f()));
  }, []);

  const checkNow = async () => {
    setChecking(true);
    try {
      const c = await appUpdate.check();
      setState(c);
      if (!c.reachable) toast(t("Couldn't get update info right now. Try again later"));
      else if (!c.available) toast(t("gachamod {version} is up to date", { version: c.current }));
    } catch (e) { toast(errorText(e), true); }
    finally { setChecking(false); }
  };

  const install = async () => {
    setInstalling(true);
    // gachamod closes once the installer starts
    try { await appUpdate.install(); }
    catch (e) { toast(errorText(e), true); setProgress(null); setInstalling(false); }
  };

  const r = state?.available ? state.release : null;
  // a revert goes back to an earlier version, so nothing about it says "new"
  const back = r?.kind === "revert";
  const ready = !!state?.ready;
  const downloading = !!progress && !ready;
  // a forced update installs at close even with updates set to only tell
  const atClose = auto || !!r?.force;
  const closes = back ? t("gachamod closes, goes back to {version}, and opens again", { version: r.version }) : t("gachamod closes, updates, and opens again");
  const hint = installing ? closes
    : ready ? (atClose ? t("Installs when you close gachamod, or restart now to get it") : t("Restart gachamod to install it"))
    : downloading ? (back ? t("Downloads in the background and installs when you close gachamod") : t("New versions download in the background and install when you close gachamod"))
    : closes;
  // the same steps gachamod setup shows once gachamod closes, so the update reads as one thing
  const steps: StepItem[] | null = ready || downloading || installing ? [
    { id: "download", state: ready ? "ok" : "now",
      label: !progress || ready ? t("Download gachamod") : progress.total ? t("Downloading {done} of {total}", { done: formatBytes(progress.done), total: formatBytes(progress.total) }) : t("Downloading {done}", { done: formatBytes(progress.done) }),
      value: ready ? undefined : progress?.total ? progress.done / progress.total : null, valueLabel: t("Downloading the update") },
    { id: "verify", state: ready ? "ok" : "todo", label: t("Check the download") },
    { id: "install", state: ready && installing ? "now" : "todo", label: back ? t("Go back to {version}", { version: r.version }) : t("Update gachamod") },
  ] : null;
  return (
    <div className="set-rows set-update">
      <div className="set-row" id="set-app-updates">
        <span><b><Hint tip={t("gachamod looks for a new version at start and every 6 hours. Off, it never looks by itself: use Check now")}>{t("Update gachamod automatically")}</Hint></b></span>
        <Segmented size="sm" label={t("Update gachamod automatically")} value={mode} options={UPDATE_MODES}
          onChange={(v) => { if (v !== mode) void appUpdateModePref.set(v, MODE_SAID[v]); }} />
      </div>
      <div className="set-row" id="set-app-check">
        <span><b>{t("Check for updates")}</b></span>
        <Button size="sm" busy={checking} onClick={() => void checkNow()} title={t("Look for a gachamod update now")}>{t("Check now")}</Button>
      </div>
      {r && (
        <div className="set-row">
          <span><b>{back ? t("gachamod is going back to {version}", { version: r.version })
            : r.version === state?.current ? (ready ? t("An update for gachamod is ready") : t("An update for gachamod is out"))
            : ready ? t("gachamod {version} is ready", { version: r.version })
            : r.kind === "fix" ? t("gachamod {version} is out with fixes", { version: r.version })
            : t("gachamod {version} is out", { version: r.version })}</b>
            <span className="hint">{hint}</span>
            {steps && <Steps compact items={steps} />}
          </span>
          <Button size="sm" variant="ghost" icon="external" onClick={() => shell.openUrl(r.url).catch((e) => toast(errorText(e), true))} title={t("Open the release notes on GitHub")}>{back ? t("Release notes") : t("See what's new")}</Button>
          <Button size="sm" variant="primary" icon="install" busy={installing || downloading} onClick={() => void install()}
            title={back ? (ready ? t("Close gachamod, install {version}, and open it again", { version: r.version }) : t("Download {version}, then close gachamod, install it, and open it again", { version: r.version }))
              : ready ? t("Close gachamod, install the update, and open it again") : t("Download the update, then close gachamod, install it, and open it again")}>
            {back ? (ready ? t("Restart to go back") : t("Go back now")) : ready ? t("Restart to update") : t("Update now")}
          </Button>
        </div>
      )}
    </div>
  );
}
