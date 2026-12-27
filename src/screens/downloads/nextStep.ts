// The button for a download that didn't go in, or needs something more (install.rs, `next`). Used by its row in Downloads and by
// the toast.
import { backups, errorText, installs, queue, shell, type GameId, type NextStep, type ToastEvent } from "../../lib/api";
import { gameShort } from "../../lib/games";
import { isAbort, queueLatest } from "../../lib/gamebanana";
import { t } from "../../lib/i18n";
import { pickGameFolder } from "../../lib/setup";
import { allGames, emitApp, go, setGame } from "../../lib/store";
import { viewMod } from "../../lib/toastGo";
import { toast } from "../../ui/toast";
import { openLink } from "../browse/links";

/** Undo for files an install put over others: gives those back by the backups taken before, then says `done`. */
export function putBack(game: GameId, ids: string | string[], done: string): { label: string; run: () => void } {
  const run = async () => {
    try { for (const id of [ids].flat()) await backups.restore(id); toast(done); } catch (e) { toast(errorText(e), true); }
    emitApp({ type: "library-refresh", game });
  };
  return { label: t("Undo"), run: () => void run() };
}

/** The message for a toast with that Undo: it needn't say where else to undo it. */
export const withUndo = (text: string) => text.replace(". Undo it in the mod's details", "");

/** Download the mod that `item` waits for. Once it's in, the waiting download goes in by itself (runner.rs). Its page instead, when
 *  GameBanana doesn't have a file of it. */
async function getMod(game: GameId, id: number, isIn: boolean) {
  const page = () => { setGame(game); go({ view: "browse", modId: id }); };
  try {
    const got = await queueLatest(game, id);
    const name = got && (got.req.meta.name || got.req.fileName);
    if (name) toast(isIn ? t("Downloading {name}", { name }) : t("Downloading {name}. The other one goes in after it", { name })); else page();
  } catch (e) { if (!isAbort(e)) toast(errorText(e), true, { label: t("Open mod page"), run: page }); }
}

/** The button that installs a row's file once more, next to the mod that has the same files. */
export function installAgain(item: number): { label: string; run: () => void } {
  const run = async () => {
    try {
      const row = (await queue.get()).items.find((i) => i.id === item);
      if (row) await queue.add({ ...row.req, meta: { ...row.req.meta, again: true } });
    } catch (e) { toast(errorText(e), true); }
  };
  return { label: t("Install it again"), run: () => void run() };
}

/** Install the file of a row in another game, and go there. */
async function inOther(item: number, game: GameId) {
  try {
    const row = (await queue.get()).items.find((i) => i.id === item), path = row?.req.localPath ?? row?.archive;
    if (!path) return;
    setGame(game);
    await installs.local(game, [path]);
  } catch (e) { toast(errorText(e), true); }
}

/** `isIn`: the download itself is installed already and only lacks something. */
export function nextStep(item: number, game: GameId, next: NextStep | null | undefined, isIn = false): { label: string; title?: string; run: () => Promise<void> } | null {
  if (!next) return null;
  switch (next.do) {
    case "getMod": return { label: t("Get that mod"), title: isIn ? next.name && t("Downloads {name}", { name: next.name }) : next.name ? t("Downloads {name}. This one goes in after it", { name: next.name }) : t("Downloads the other mod. This one goes in after it"), run: () => getMod(game, next.id, isIn) };
    case "open": return { label: t("Open {name}", { name: next.name }), title: next.url, run: async () => { openLink(next.url); } };
    case "pickGame": return { label: t("Pick the game folder"), run: async () => { if (await pickGameFolder(game)) await queue.retry(item); } };
    case "reShade": return { label: t("Set up ReShade"), run: async () => { setGame(game); go({ view: "settings", section: "reshade" }); } };
    case "problems": return { label: t("See Problems"), run: async () => { setGame(game); go({ view: "library", tab: "problems" }); } };
    case "otherGame": return { label: t("Install in {game}", { game: gameShort(allGames().find((g) => g.id === next.game)) || next.game }), run: () => inOther(item, next.game) };
    case "gameFolder": return { label: t("Try again"), run: async () => { await queue.retry(item).catch((e) => toast(errorText(e), true)); } };
  }
}

/** What the backend says about a download that isn't a mod for the loader or didn't go in, with the buttons that help, and any other
 *  message. gachamod's own window (App.tsx) and the menu over a game (ingame/Overlay.tsx) say it the same way. */
export function sayDownload(p: ToastEvent) {
  const o = p.open, f = p.failed, e = p.elsewhere;
  const reveal = (path: string, label: string) => ({ label, run: () => { shell.revealPath(path).catch((x) => toast(errorText(x), true)); } });
  // what gachamod can do with it, and the file
  if (e) {
    const file = e.file ? reveal(e.file, t("Show file")) : undefined, step = nextStep(e.item, e.game, e.next);
    if (step) toast(p.text, true, { label: step.label, run: () => void step.run() }, file); else toast(p.text, true, file);
    return;
  }
  // a failed download or install can be tried again from the toast, as from its row in Downloads
  const retry = f ? { label: t("Retry"), run: () => { queue.retry(f.item).catch((x) => toast(errorText(x), true)); } } : undefined;
  const show = f?.file ?? p.reveal, page = f?.page;
  if (!o && show) toast(p.text, !!p.bad, reveal(show, f?.file ? t("Show file") : t("Show folder")), retry);
  // refused there: the file comes through the browser
  else if (page) toast(p.text, true, { label: page.includes("gamebanana.com") ? t("Open on GameBanana") : t("Open the page"), run: () => { shell.openUrl(page).catch((x) => toast(errorText(x), true)); } }, retry);
  else toast(p.text, !!p.bad, o ? viewMod(o.game, o.modId, o.page) : retry);
}
