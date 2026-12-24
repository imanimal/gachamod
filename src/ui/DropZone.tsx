// Drop files anywhere on the window: .gmod files open the pack importer (MODTOOLS), archives and folders install
// into the current game (ONLINE). Uses Tauri's drag-drop events (they carry real paths).
// Over a drag target of the app (ui/dnd.ts: an outfit tab, a character, a profile) the files install first, then that
// target's action runs on the new mods; the target lights up with a ghost saying so instead of the window-wide card.
// Files of our own drag out of the window coming back (ui/dnd.ts ownFiles) are never installed again: a drop on a
// target does its action, anywhere else nothing. Owner: dnd.
import { useEffect, useState } from "react";
import { Icon } from "./Icon";
import { inTauri } from "../lib/tauri";
import { currentGame, emitApp } from "../lib/store";
import { errorText, isPackFile } from "../lib/api";
import { toast } from "./toast";
import { t } from "../lib/i18n";
import { gameName } from "../lib/games";
import { filesOver, filesTarget, ownFiles } from "./dnd";
import { pressed } from "../lib/clickWait";

/** A part of a screen that takes some drops itself (a mod's preview takes images). It wins over the window-wide
 *  drop while the pointer is over its element and `accepts` the dragged paths. */
export interface DropTarget {
  el: () => HTMLElement | null;
  accepts: (paths: string[]) => boolean;
  onOver: (over: boolean) => void;
  onDrop: (paths: string[]) => void;
}
const targets = new Set<DropTarget>();
export function addDropTarget(t: DropTarget): () => void {
  targets.add(t);
  return () => { targets.delete(t); t.onOver(false); };
}
// Tauri gives physical pixels; element boxes are CSS pixels
const css = (pos: { x: number; y: number }) => ({ x: pos.x / window.devicePixelRatio, y: pos.y / window.devicePixelRatio });
function targetAt(pos: { x: number; y: number }, paths: string[]): DropTarget | null {
  const { x, y } = css(pos);
  for (const t of targets) {
    const r = t.el()?.getBoundingClientRect();
    if (r && x >= r.left && x <= r.right && y >= r.top && y <= r.bottom && t.accepts(paths)) return t;
  }
  return null;
}

export function DropZone() {
  const [over, setOver] = useState(false);
  useEffect(() => {
    if (!inTauri()) return;
    let off: (() => void) | undefined;
    let gone = false;
    let dragged: string[] = [];
    let hot: DropTarget | null = null;
    let own: ReturnType<typeof ownFiles> = null;
    const setHot = (t: DropTarget | null) => { if (t !== hot) { hot?.onOver(false); hot = t; t?.onOver(true); } };
    const game = () => currentGame()?.id ?? "";
    void import("@tauri-apps/api/webview").then(({ getCurrentWebview }) => getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type === "enter" || p.type === "over") {
        if (p.type === "enter") { dragged = p.paths; own = ownFiles(dragged); }
        const at = css(p.position);
        if (own) { own.over(at.x, at.y); return; }
        const t = targetAt(p.position, dragged);
        setHot(t);
        const onApp = !t && filesOver(at.x, at.y, game(), dragged.length);
        setOver(!t && !onApp);
      } else if (p.type === "leave") {
        own?.leave();
        own = null;
        setHot(null);
        filesOver(null);
        setOver(false);
      } else if (p.type === "drop") pressed("", () => {
        setOver(false);
        filesOver(null);
        const at = css(p.position);
        const mine = own ?? ownFiles(p.paths);
        own = null;
        if (mine) { mine.drop(at.x, at.y); return; }
        const target = targetAt(p.position, p.paths);
        setHot(null);
        if (target) { target.onDrop(p.paths); return; }
        const packs = p.paths.filter(isPackFile);
        const rest = p.paths.filter((x) => !isPackFile(x));
        packs.forEach((path) => emitApp({ type: "open-pack", path }));
        if (!rest.length) return;
        const g = game();
        if (!g) { toast(t("Set up a game first, then drop mods on the window"), true); return; }
        const then = filesTarget(at.x, at.y, g);
        if (then) void installThen(g, rest, then);
        else emitApp({ type: "install-paths", paths: rest });
      });
    })).then((u) => { if (gone) u(); else off = u; });
    return () => { gone = true; off?.(); filesOver(null); };
  }, []);
  if (!over) return null;
  const g = currentGame();
  return (
    <div className="dropzone" aria-hidden="true">
      <div className="dropzone-card">
        <Icon name="import" />
        <strong>{t("Drop to add")}</strong>
        <span>{g ? t("Mods install into {game}.", { game: gameName(g) })
          : t("Mods install into the current game.")}</span>
      </div>
    </div>
  );
}

/** Install dropped files, then run the drop target's action on the mods they made. */
async function installThen(game: string, paths: string[], then: (ids: string[]) => Promise<void> | void) {
  try {
    const { installFiles } = await import("../lib/gbDrop");
    const ids = await installFiles(game, paths);
    if (ids.length) await then(ids);
  } catch (e) { toast(errorText(e), true); }
}
