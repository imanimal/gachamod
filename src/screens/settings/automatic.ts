// Settings other areas read: everything the app does by itself (each can be turned off) and how long removed mods
// keep their files. Live prefs (lib/prefs.ts): change one in Settings and every reader sees it at once.
// Owner: SETTINGS/AI area.
import { library } from "../../lib/api";
import { t, tn } from "../../lib/i18n";
import { pref } from "../../lib/prefs";

const flag = (key: string, fallback: boolean) =>
  pref<boolean>(key, fallback, (r) => (r === "1" ? true : r === "0" ? false : undefined), (v) => (v ? "1" : "0"));

/** What gachamod does about its own new versions, looking at start and every 6 hours (src-tauri commands/app.rs
 *  reads the same key): "1" downloads them and installs at quit, "tell" only says one is out, "0" never looks. */
export type AppUpdateMode = "1" | "tell" | "0";
export const appUpdateModePref = pref<AppUpdateMode>("app.updateCheck", "1", (r) => (r === "1" || r === "tell" || r === "0" ? r : undefined), (v) => v);
/** Look up installed GameBanana mods for updates when Mods opens and every 30 minutes. */
export const modUpdateCheckPref = flag("updates.check", true);
/** Keep the downloaded .zip/.7z after installing (the downloader reads "downloads.keep"). Off deletes them. */
export const keepArchivesPref = flag("downloads.keep", false);
/** An archive that holds several mods installs all of them as one mod without asking (the downloader reads
 *  "downloads.allParts", on unless it is "0"). Off shows the picker. */
export const installAllPartsPref = flag("downloads.allParts", true);
/** A mod turns on as soon as it installs (screens/library/afterInstall.ts). Its character's other skin goes off, by
 *  the "<game>.oneSkin" rule. Off, new mods wait in Mods, turned off. */
export const enableNewPref = flag("mods.enableNew", true);
/** A download whose files gachamod couldn't place (no .ini, nothing that says where they go) goes in Mods as it came;
 *  this asks to look at them (App.tsx). Off, the Downloads row still says so. */
/** Days removed mods keep their files in the app's trash (backend setting "trash.days", 0 to 3650, default 0).
 *  0 deletes the files 10 minutes after the removal, so Undo has them; a short record with the GameBanana link always stays in Mods, Trash. */
export const trashDaysPref = pref<number>("trash.days", 0,
  (r) => { const n = Number.parseInt(r, 10); return Number.isFinite(n) ? Math.max(0, Math.min(3650, n)) : undefined; }, (v) => String(v));
export const useTrashDays = () => trashDaysPref.use();
/** How many removed mods lose their files the moment the trash keeps them `days` days. Only fewer days than now lose any.
 *  That can't be undone, so whoever sets it says so first. */
export async function trashGoing(days: number): Promise<number> {
  await trashDaysPref.ready;
  if (days >= trashDaysPref.get()) return 0;
  await unsourcedPref.ready;
  // the ones Undo still brings back stay (gacha-core library/removed.rs)
  const now = Date.now() / 1000, waits = (e: { source: unknown }) => (e.source || unsourcedPref.get() !== "delete" ? 600 : 0);
  return (await library.archive(null)).filter((e) => e.trashId !== null && e.removedAt + Math.max(days * 86400, waits(e)) <= now).length;
}

/** Deleting the files of a removed mod with no GameBanana link (backend setting "trash.unsourced"): "ask" asks each
 *  time in Mods, Trash, "recycle" moves them to the Recycle Bin, "delete" deletes them for good. When files leave the
 *  trash by themselves (trash.days), only "delete" deletes them, at once; "ask" and "recycle" use the Recycle Bin. */
export type UnsourcedMode = "ask" | "recycle" | "delete";
export const unsourcedPref = pref<UnsourcedMode>("trash.unsourced", "ask",
  (r) => (r === "ask" || r === "recycle" || r === "delete" ? r : undefined), (v) => v);
export const useUnsourced = () => unsourcedPref.use();

/** What a control that removes these mods says (library/data.ts removeMods): Move to trash while the trash keeps files,
 *  else Delete, with what becomes of the files and how the mods come back in the tip. Without a list: any mods. */
export function removeWords(list?: Array<{ source: unknown }>): { label: string; title: string } {
  const days = trashDaysPref.get(), many = list?.length !== 1;
  if (days > 0) {
    return { label: t("Move to trash"), title: many
      ? tn(days, "The files stay on your PC for {n} day. Undo or Mods, Trash puts them back", "The files stay on your PC for {n} days. Undo or Mods, Trash puts them back")
      : tn(days, "The files stay on your PC for {n} day. Undo or Mods, Trash puts it back", "The files stay on your PC for {n} days. Undo or Mods, Trash puts it back") };
  }
  const asks = unsourcedPref.get() === "delete";
  const title = list?.length && list.every((m) => m.source)
    ? many ? t("Undo works for 10 minutes. After that, Mods, Trash can download them again from GameBanana")
      : t("Undo works for 10 minutes. After that, Mods, Trash can download it again from GameBanana")
    : list?.length && !list.some((m) => m.source)
      ? asks ? t("The files are deleted for good. Without a GameBanana link, Undo can't bring them back, so you're asked first")
        : t("The files go to the Recycle Bin after 10 minutes. Until then, Undo puts them back")
      : asks ? t("Undo works for 10 minutes for mods from GameBanana, and Mods, Trash can download them again after that. You're asked about the others first")
        : t("Undo works for 10 minutes. After that, Mods, Trash can download the ones from GameBanana again, and the files of the others go to the Recycle Bin");
  return { label: t("Delete"), title };
}
