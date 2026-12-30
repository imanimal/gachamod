// Share codes (pack/code.rs): one press puts a mod, a profile or a library on the clipboard as a line of text, and
// one press opens a copied one in the import window. Owner: MODTOOLS area.
import { errorText, packs, type ExportRequest } from "../../lib/api";
import { t, tn } from "../../lib/i18n";
import { oxford } from "../../lib/notes";
import { onWindows } from "../../lib/platform";
import { emitApp } from "../../lib/store";
import { toast } from "../../ui/toast";

export type CodeWhat = Partial<Omit<ExportRequest, "game" | "dest" | "files">> & Pick<ExportRequest, "game">;

/** Without the player's notes, and with their options and key changes, unless `what` says otherwise. */
export async function copyShareCode(what: CodeWhat): Promise<void> {
  try {
    // on Windows the app writes the clipboard itself: the window may not any more once it has waited for the code
    const c = await packs.code({ includeVars: true, skipNotes: true, ...what }, onWindows);
    if (!onWindows) await navigator.clipboard.writeText(c.code);
    const copied = c.mods ? tn(c.mods, "Copied a share code for {n} mod. Paste it in a chat.", "Copied a share code for {n} mods. Paste it in a chat.") : t("Copied a share code. Paste it in a chat.");
    toast(copied);
    if (!c.unlinked) return;
    const rest = c.unlinked - c.unlinkedNames.length;
    const names = oxford(rest > 0 ? [...c.unlinkedNames, t("{n} more", { n: rest })] : c.unlinkedNames, 99);
    toast(t("No GameBanana link, so the code only names {mods}.", { mods: names }), "info");
  } catch (e) { toast(errorText(e), true); }
}

export async function pasteShareCode(): Promise<void> {
  try {
    // and reads it itself: the window would have to ask for it
    const text = onWindows ? null : await navigator.clipboard.readText();
    emitApp({ type: "open-pack", path: await packs.openCode(text) });
  } catch (e) { toast(errorText(e), true); }
}
