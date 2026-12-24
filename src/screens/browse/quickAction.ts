// A GameBanana mod's main button, from what the library and the queue have of it: install the newest file, update it,
// show it in Mods, reinstall a removed one, pick the parts of a download or follow it in Downloads. A Browse card's
// corner button and the banner's main button use it, and both answer to I. Owner: BROWSE area.
import type { GameId } from "../../lib/api";
import type { QueueItem } from "../../lib/api/online";
import type { IconName } from "../../ui/Icon";
import { go } from "../../lib/store";
import { showInMods } from "../library/reveal";
import { installLatest } from "./actions";
import { openVariantPicker } from "./cardQueue";
import type { LibIndex } from "./state";
import { t } from "../../lib/i18n";

export interface QuickAction {
  icon: IconName;
  /** The button's words ("Install"). */
  text: string;
  /** Its tip, which names the key (I). */
  label: string;
  run: () => Promise<void> | void;
}

/** `q`: the mod's row in the queue (useQueueItem). */
export function quickAction(game: GameId, modId: number, lib: LibIndex, q: QueueItem | undefined): QuickAction {
  const inst = lib.byMod.get(modId);
  const upd = inst?.find((m) => m.updateAvailable);
  const arch = !inst && lib.archived.get(modId);
  if (q?.state === "needsChoice") return { icon: "layers", text: q.home ? t("Pick the mod") : t("Pick parts"), label: q.home ? t("Pick the mod this goes into (I)") : t("Pick the parts to install (I)"), run: () => openVariantPicker(q.id) };
  if (q) return { icon: "downloads", text: t("Show in Downloads"), label: t("Show in Downloads (I)"), run: () => go("downloads") };
  if (upd) return { icon: "update", text: t("Update"), label: t("Update to the newest file (I)"), run: () => installLatest(game, modId, upd.id, false, false) };
  if (inst) return { icon: "mods", text: t("Show in Mods"), label: t("Show in Mods (I)"), run: () => showInMods(game, inst[0]!) };
  if (arch) return { icon: "install", text: t("Reinstall"), label: t("Reinstall. Your settings for it come back (I)"), run: () => installLatest(game, modId, undefined, true, false) };
  return { icon: "install", text: t("Install"), label: t("Install the newest file (I)"), run: () => installLatest(game, modId, undefined, false, false) };
}
