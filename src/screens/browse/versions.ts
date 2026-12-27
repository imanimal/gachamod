// Versions of the same thing inside a mod (its .pak sets that replace the same models): which one goes into the game. Owner: BROWSE area.
import { library, type ProblemFix } from "../../lib/api";
import { record } from "../../lib/history";
import { t } from "../../lib/i18n";
import { publish } from "../library/data";
import { keysChanged } from "../../ui/KeyEditor";
import type { Versions } from "./cardQueue";

/** "Coat_NoMask_P" is "Coat_NoMask". `key`: its path in the mod. */
export const versionName = (key: string) => key.slice(key.lastIndexOf("/") + 1).replace(/_P$/i, "");

/** Put another version into the game, with Undo. */
export async function pickVersion(v: Versions, key: string) {
  const pick = async (k: string) => {
    publish(v.game, { changed: [await library.updateMeta(v.game, v.modId, { pick: k })], removed: [], notes: [] });
    // the list of problems and the mod's details say which one it is
    keysChanged(v.game, v.modId);
  };
  await pick(key);
  const p = { version: versionName(key), name: v.name };
  record({ label: t("Picked {version} in {name}", p), undo: () => pick(v.now), redo: () => pick(key) });
}

const WHAT: Record<string, () => string> = { outfit: () => t("Outfit"), weapon: () => t("Weapon"), vehicle: () => t("Vehicle") };
/** Which choice it is and out of how many: "Weapon: pick 1 of 3", with `names` the ones there are, the one in the game now first. */
export function versionLine(fix: ProblemFix, names = false): string {
  const p = { what: WHAT[fix.to ?? ""]?.() ?? fix.to ?? t("This mod"), n: fix.inis.length };
  return names ? t("{what}: pick 1 of {n}: {list}", { ...p, list: fix.inis.map(versionName).join(", ") }) : t("{what}: pick 1 of {n}", p);
}
