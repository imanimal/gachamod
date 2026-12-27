// Settings › For mod makers, for the game picked in the sidebar: Files and logs (the loader folder and d3dx.ini,
// reloading mods, the shader cache, frame dumps, wiping saved mod options and the 3DMigoto log, here), Mod maker
// switches (MigotoSection in Launch.tsx, 3DMigoto's switches from the game's launch config) and Find a hash (modtools
// HashLookupPanel). Owner: SETTINGS/AI area; MODTOOLS owns Find a hash.
import { useCallback, useEffect, useRef, useState } from "react";
import { Badge, Button, Panel, Toggle, formatBytes } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { dev, errorText, shell, type DevStatus, type GameState } from "../../lib/api";
import { currentGame, go, useGame } from "../../lib/store";
import { record } from "../../lib/history";
import { registerCommands } from "../../lib/search";
import { autoReloadPref } from "../../lib/reload";
import { reloadShortcutPref } from "../../lib/prefs";
import { ReloadAfterChangeSwitch } from "./Sections";
import { MigotoSection } from "./Launch";
import { settingsWhere } from "./settingsSearch";
import { t, tn } from "../../lib/i18n";
import { gameName, gameShort, loadsItself } from "../../lib/games";
import "../tools/tools.css";

async function clearShaderCache(g: GameState) {
  if (g.running) { toast(t("Close the game first. It rebuilds the shader cache on the next start")); return; }
  try { const b = await dev.clearShaderCache(g.id); toast(b ? t("Freed {size}", { size: formatBytes(b) }) : t("The shader cache is already empty")); }
  catch (e) { toast(errorText(e), true); }
}

registerCommands("settings.makers", () => {
  const g = currentGame();
  // clearing waits for the game to close
  if (!g || g.running) return [];
  return [{ id: "act:clear-cache", title: t("Clear shader cache"), section: "Actions", icon: "trash", where: settingsWhere("dev"),
    keywords: "shader cache clear delete wipe rebuild free space", run: () => void clearShaderCache(g) }];
});

/** Files and logs, for the game picked in the sidebar. */
export function FilesAndLogsSection() {
  const game = useGame();
  return game && !loadsItself(game) ? <DevSection key={game.id} game={game} /> : null;
}

/** Mod maker switches, for the game picked in the sidebar. */
export function MakerSwitchesSection() {
  const game = useGame();
  return game && !loadsItself(game) ? <MigotoSection game={game} /> : null;
}

/** "Reload automatically": the same setting as Settings, Mods (a per-game row there). */
function AutoReload({ game }: { game: GameState }) {
  const auto = autoReloadPref(game.id);
  const on = auto.use();
  return <Toggle size="sm" label={t("Reload automatically")} checked={on}
    onChange={(v) => void auto.set(v, v ? t("{game} reloads mods automatically", { game: gameShort(game) }) : t("You press {game}'s reload key yourself", { game: gameShort(game) }))}
    title={t("Changes you make in the menu over the game reload it by themselves when they need to. Changes made in gachamod wait until you press the game's reload key")} />;
}

function DevSection({ game }: { game: GameState }) {
  const [st, setSt] = useState<DevStatus | null>(null);
  // why the loader folder or the log couldn't be read, said where the sizes and the log would be
  const [stError, setStError] = useState<string | null>(null);
  const [log, setLog] = useState<string | null>(null);
  const [logError, setLogError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const reloadKey = reloadShortcutPref.use();
  const live = useRef(true);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);

  const load = useCallback(() => {
    dev.status(game.id).then((s) => { if (live.current) { setSt(s); setStError(null); } })
      .catch((e) => { if (live.current) { setSt(null); setStError(errorText(e)); } });
  }, [game.id]);
  const loadLog = useCallback(() => {
    dev.logTail(game.id, 400).then((text) => { if (live.current) { setLog(text); setLogError(null); } })
      .catch((e) => { if (live.current) setLogError(errorText(e)); });
  }, [game.id]);
  /** A size while the folder is read: "…", or nothing once the read failed (the note above says why). */
  const pending = stError ? "" : "…";
  useEffect(() => { load(); loadLog(); }, [load, loadLog]);

  const run = async (key: string, job: () => Promise<unknown>) => {
    setBusy(key);
    try { await job(); } catch (e) { toast(errorText(e), true); } finally { if (live.current) setBusy(null); load(); }
  };
  // acts at once: the old file is kept as d3dx_user.ini.wiped.bak, and Undo puts it back
  const wipeOptions = async () => {
    const id = game.id;
    if (!await dev.wipeUserConfig(id)) { toast(t("No mod has saved options to reset")); return; }
    record({ label: t("Reset every mod's saved options"), undo: () => dev.unwipeUserConfig(id).finally(load), redo: () => dev.wipeUserConfig(id).finally(load) });
  };
  // swaps the options in place with the copy in d3dx_user.ini.wiped.bak. The options that were in place become the
  // copy, so each press (and Undo, and Redo) can be reversed by another swap and nothing newer is lost
  const putBackOptions = async () => {
    const id = game.id;
    await dev.unwipeUserConfig(id);
    const swap = () => dev.unwipeUserConfig(id).finally(load);
    record({ label: t("Put back every mod's saved options"), undo: swap, redo: swap });
  };
  const open = (p: string | null | undefined) => { if (p) shell.openPath(p).catch((e) => toast(errorText(e), true)); };
  const show = (p: string | null | undefined) => { if (p) shell.revealPath(p).catch((e) => toast(errorText(e), true)); };
  const noImporter = !game.importerDir && !game.modsDir;

  return (
    <Panel title={t("Files and logs")} icon="bug" id="dev">
      {noImporter
        ? <p className="hint">{t("Set {game}'s mod loader folder first.", { game: gameName(game) })} <Button size="sm" variant="ghost" icon="folder" onClick={() => go({ view: "settings", section: "games" })}>{t("Game folders")}</Button></p>
        : <>
          {stError && (
            <p className="hint row"><span>{t("Couldn't read the loader folder: {error}", { error: stError })}</span>
              <Button size="sm" icon="refresh" onClick={load} title={t("Read the loader folder again")}>{t("Try again")}</Button></p>
          )}
          <div className="toolbar tools-open">
            <Button icon="folder" onClick={() => open(game.importerDir)} disabled={!game.importerDir} title={game.importerDir ? t("Open the folder with d3dx.ini and Mods") : t("Set up a game first")}>{t("Loader folder")}</Button>
            <Button icon="file" onClick={() => open(st?.d3dxIni)} disabled={!st?.d3dxIni} title={st?.d3dxIni ? t("3DMigoto's main settings") : t("This file isn't there yet")}>d3dx.ini</Button>
            <Button icon="file" onClick={() => open(st?.d3dxUserIni)} disabled={!st?.d3dxUserIni} title={st?.d3dxUserIni ? t("Saved mod options") : t("This file isn't there yet")}>d3dx_user.ini</Button>
            <Button icon="folder" onClick={() => open(st?.shaderFixes.path)} disabled={!st?.shaderFixes.files} title={st?.shaderFixes.files ? t("Open the ShaderFixes folder") : t("No ShaderFixes folder yet")}>ShaderFixes</Button>
          </div>
          <div className="tools-dev">
            <div className="tools-dev-row">
              <span><b>{t("Reload mods in game")}</b></span>
              <AutoReload key={game.id} game={game} />
              <Button icon="refresh" busy={busy === "reload"} disabled={!game.running}
                title={!game.running ? t("{game} isn't running", { game: gameName(game) }) : reloadKey ? t("Bring the game to the front and press {key} ({shortcut})", { key: game.reloadKey || "F10", shortcut: reloadKey })
                  : t("Bring the game to the front and press {key}", { key: game.reloadKey || "F10" })}
                onClick={() => void run("reload", () => dev.reload(game.id))}>{t("Reload")}</Button>
            </div>
            <div className="tools-dev-row">
              <span><b>{t("Reload mods after each change")}</b></span>
              <ReloadAfterChangeSwitch size="sm" />
            </div>
            <div className="tools-dev-row">
              <span><b>{t("Shader cache")}</b><span className="hint">{st ? tn(st.shaderCache.files, "{size}, {n} file. It rebuilds on the next start", "{size}, {n} files. It rebuilds on the next start", { size: formatBytes(st.shaderCache.bytes) }) : pending}</span></span>
              <Button icon="folder" onClick={() => open(st?.shaderCache.path)} disabled={!st?.shaderCache.files} title={st?.shaderCache.files ? t("Open the ShaderCache folder") : t("There are none yet")}>{t("Open")}</Button>
              <Button icon="trash" busy={busy === "cache"} disabled={!st?.shaderCache.bytes || game.running} title={game.running ? t("Close the game first") : t("Delete the shader cache. The game rebuilds it on the next start")}
                onClick={() => void run("cache", () => dev.clearShaderCache(game.id))}>{t("Clear")}</Button>
            </div>
            <div className="tools-dev-row">
              <span><b>{t("Frame dumps")}</b><span className="hint">{st ? t("{size} in FrameAnalysis folders in the loader folder", { size: formatBytes(st.frameDumps.bytes) }) : pending}</span></span>
              <Button icon="folder" onClick={() => open(st?.frameDumps.path)} disabled={!st?.frameDumps.bytes} title={st?.frameDumps.bytes ? t("Open the loader folder. The FrameAnalysis folders are in it") : t("There are none yet")}>{t("Open")}</Button>
              <Button icon="trash" busy={busy === "dumps"} disabled={!st?.frameDumps.bytes} title={st?.frameDumps.bytes ? t("Move the FrameAnalysis folders to the Recycle Bin") : t("There are none yet")}
                onClick={() => void run("dumps", async () => { const b = await dev.clearFrameDumps(game.id); toast(t("Moved {size} of frame dumps to the Recycle Bin", { size: formatBytes(b) })); })}>{t("Delete")}</Button>
            </div>
            <div className="tools-dev-row">
              <span><b>{t("Saved mod options")}</b><span className="hint">{t("Resets every mod's options. A copy is kept as d3dx_user.ini.wiped.bak in the loader folder")}</span></span>
              {st?.wipedBak && <>
                <Button icon="folder" onClick={() => show(st.wipedBak)} title={t("Show the copy in File Explorer")}>{t("Show copy")}</Button>
                <Button icon="undo" busy={busy === "putback"} disabled={game.running} title={game.running ? t("Close the game first") : t("Swap the options now saved with the copy. The current options are kept as the copy, so Put back again (or Undo, Ctrl+Z) brings them back")}
                  onClick={() => void run("putback", putBackOptions)}>{t("Put back")}</Button>
              </>}
              <Button variant="danger" icon="trash" busy={busy === "wipe"} disabled={!st?.d3dxUserIni || game.running} title={game.running ? t("Close the game first") : t("Reset every mod's options. A copy is kept as d3dx_user.ini.wiped.bak, and Undo (Ctrl+Z) puts it back")}
                onClick={() => void run("wipe", wipeOptions)}>{t("Wipe")}</Button>
            </div>
          </div>
          <div className="tools-log">
            <div className="row"><b className="grow">{t("3DMigoto log")}</b>{st?.log.bytes ? <Badge>{formatBytes(st.log.bytes)}</Badge> : null}
              <Button size="sm" variant="ghost" icon="refresh" onClick={loadLog} title={t("Read the log again")}>{t("Refresh")}</Button>
              <Button size="sm" variant="ghost" icon="external" disabled={!st?.log.bytes} onClick={() => open(st?.log.path)} title={st?.log.bytes ? t("Open the log file") : t("This file isn't there yet")}>{t("Open")}</Button>
              <Button size="sm" variant="ghost" icon="sliders" onClick={() => go({ view: "settings", section: "migoto" })}
                title={t("Goes to Mod maker switches below: the log level, hunting mode, and the rest of 3DMigoto's switches")}>{t("Log settings")}</Button>
            </div>
            <pre className="tools-log-text selectable">{logError ? t("Couldn't read the log: {error}. Refresh reads it again.", { error: logError })
              : log === null ? "…" : log || t("No log yet. Pick a log level in Log settings, then start the game.")}</pre>
          </div>
        </>}
    </Panel>
  );
}
