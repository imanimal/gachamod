// What the backend says about a mod that went in, as this window's message, with what comes after it: a new mod is turned on, and a
// running game loads it (lib/reload.ts). gachamod's own window and the menu over a game do the same, and each install is one window's
// (`ToastEvent.menu`, src-tauri background.rs `say`). Owner: LIBRARY area.
import type { ToastEvent } from "../../lib/api";
import { t, tb } from "../../lib/i18n";
import { stillNeeds } from "../../lib/reload";
import { viewMod } from "../../lib/toastGo";
import { toast } from "../../ui/toast";
import { installAgain, putBack, withUndo } from "../downloads/nextStep";
import { afterInstall, installAction, sayNowUsing } from "./afterInstall";

/** Says it and does what comes after. False: it isn't about a mod that went in. */
export function sayInstall(p: ToastEvent): boolean {
  const o = p.open;
  if (!o || p.bad) return false;
  if (p.installed?.length) { void afterInstall(p.text, o.game, p.installed, p.asSent, o.page); return true; }
  if (p.replaced) { void sayNowUsing(p.text, o, p.replaced); return true; }
  if (p.here) { void say(p, [], [viewMod(o.game, o.modId, o.page), installAgain(p.here)], Promise.resolve(null)); return true; }
  const undo = p.undo ? putBack(o.game, p.undo, t("Put the mod's own files back")) : undefined;
  void say(p, [undo], [viewMod(o.game, o.modId, o.page)], stillNeeds(o.game));
  return true;
}

/** The other window's install, in the menu over the game: only what it says, and how the mod gets into the game. */
export function sayOthers(p: ToastEvent) {
  const o = p.open;
  if (o && !p.bad) void say(p, [p.installed?.length ? installAction(p.text, o.game, p.installed) : undefined], [viewMod(o.game, o.modId, o.page)], stillNeeds(o.game, false, p.installed?.length ? "new" : "files"));
}

type Act = ReturnType<typeof viewMod>;
async function say(p: ToastEvent, before: Act[], after: Act[], needs: ReturnType<typeof stillNeeds>) {
  const text = tb(p.undo ? withUndo(p.text) : p.text), n = await needs;
  const buttons = [...before, n?.act, ...after].filter((x) => !!x);
  toast(n ? n.say(text) : text, false, buttons[0], buttons[1], { tick: n?.tick });
}
