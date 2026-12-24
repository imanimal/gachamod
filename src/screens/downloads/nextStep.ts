// The button for a download that isn't a mod for the game's loader (install.rs, `elsewhere`): what gachamod can do with
// its files. Used by its row in Downloads and by the toast.
import { backups, errorText, queue, type GameId, type NextStep } from "../../lib/api";
import { t, tb } from "../../lib/i18n";
import { emitApp, go, setGame } from "../../lib/store";
import { toast } from "../../ui/toast";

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

export function nextStep(item: number, game: GameId, next: NextStep | null | undefined): { label: string; run: () => Promise<void> } | null {
  if (!next) return null;
  if (next.do === "getMod") return {
    label: t("Get that mod"),
    run: async () => { setGame(game); go({ view: "browse", modId: next.id }); },
  };
  return {
    label: t("Put in the game folder"),
    run: async () => {
      try {
        const [line, backup] = await queue.put(item);
        toast(tb(line), false, putBack(game, backup, t("Put the game's own files back")));
      } catch (e) { toast(errorText(e), true); }
    },
  };
}
