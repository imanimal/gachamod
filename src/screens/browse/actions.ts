// Small actions the browser, its cards, the drawer and the right-click menus share. Owner: BROWSE area.
import { errorText, shell, type GameId } from "../../lib/api";
import { findMember, isAbort, isNotFound, modPage, OnlyElsewhere, queueLatest, SeePage } from "../../lib/gamebanana";
import { setCreatorFlag, type CreatorFlag, type CreatorRef } from "../../lib/prefs";
import { currentRoute, go } from "../../lib/store";
import { toast, type ToastAction } from "../../ui/toast";
import { showDownloads } from "../../lib/toastGo";
import { t } from "../../lib/i18n";
import { isBlockedLink } from "../../lib/blockedMods";
import { gbModOfRoute, openGbMod } from "./state";

/** Queue a mod's best file (lib/gamebanana.ts bestFile). `replaces`: the library id it updates. `say`: a toast with Show, for places that don't
 *  show the download (a Browse card and the mod page draw it themselves, so they pass false). */
export async function installLatest(game: GameId, modId: number, replaces?: string, archived?: boolean, say = true): Promise<void> {
  const again = { label: t("Try again"), run: () => installLatest(game, modId, replaces, archived, say) };
  try {
    const item = await queueLatest(game, modId, replaces);
    if (!item) {
      const name = (await modPage(modId))?.name;
      if (name && replaces) { toast(t("Couldn't find a newer file for {mod} on GameBanana", { mod: name }), true, modPageButton(modId)); return; }
      if (name) toast(t("{name} has no file on GameBanana. The mod's page may say where to get it", { name }), true, modPageButton(modId));
      else toast(t("GameBanana didn't send that mod's page. Try again in a minute"), true, again);
      return;
    }
    if (!say) return;
    const text = replaces ? t("Updating the mod") : archived ? t("Reinstalling the mod") : t("Downloading the mod");
    toast(text, false, showDownloads());
  } catch (e) {
    if (isAbort(e)) return;
    toast(errorText(e), true, e instanceof SeePage ? modPageButton(modId) : e instanceof OnlyElsewhere || isNotFound(e) ? undefined : again);
    // its page has them
    if (e instanceof OnlyElsewhere) go({ ...currentRoute(), modId });
  }
}

/** Open mod page, at its files, unless it's open. */
export function modPageButton(modId: number): ToastAction | undefined {
  return gbModOfRoute(currentRoute()) === modId ? undefined : { label: t("Open mod page"), run: () => { wantFiles(); openGbMod(modId); } };
}

export function openExternal(url: string) {
  if (isBlockedLink(url)) { toast(t("gachamod doesn't have this mod."), true); return; }
  shell.openUrl(url).catch((e) => toast(errorText(e), true));
}

/** Copy text and say so. `done`: the toast when it worked ("Copied the link"). */
export function copyText(text: string, done: string) {
  navigator.clipboard.writeText(text).then(() => toast(done)).catch(() => toast(t("Couldn't copy to the clipboard"), true));
}

export function openCreator(id: number) { go({ view: "browse", user: id }); }

/** Find a creator's id from a name (and a mod of theirs), then act. Toasts when GameBanana doesn't know them. */
export async function withCreator(c: { id?: number | null; name: string; avatar?: string | null; modId?: number | null }, run: (c: CreatorRef) => void) {
  if (c.id) { run({ id: c.id, name: c.name, avatar: c.avatar ?? null }); return; }
  try {
    const u = await findMember(c.name, c.modId);
    if (u) run({ id: u.id, name: u.name, avatar: u.avatar ?? c.avatar ?? null });
    else toast(t("Couldn't find {name} on GameBanana", { name: c.name }), true);
  } catch (e) { toast(errorText(e), true); }
}

/** `say`: a toast with Undo, for menus that close and don't show the creator's state (the creator page's buttons do). */
export function flagCreator(c: { id?: number | null; name: string; avatar?: string | null; modId?: number | null }, flag: CreatorFlag, on: boolean, say = true) {
  void withCreator(c, (ref) => setCreatorFlag(ref, flag, on, say));
}

// The drawer reads this once when it opens, to scroll to its files ("Choose a file" in a menu).
let focusFiles = false;
export function wantFiles() { focusFiles = true; }
export function takeWantFiles(): boolean { const v = focusFiles; focusFiles = false; return v; }
