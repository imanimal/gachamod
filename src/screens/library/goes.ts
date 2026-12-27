// Mods whose files go somewhere else than Mods while they are on (gacha-core placed.rs): what their card and details say about it.
// Owner: LIBRARY area.
import type { Goes } from "../../lib/api";
import { t } from "../../lib/i18n";
import type { IconName } from "../../ui/Icon";

const GOES: Record<Goes, { icon: IconName; label: string; place: string; title: string }> = {
  sounds: { icon: "music", label: t("Sounds"), place: t("The game's sound packages"), title: t("Changes sounds in the game from the next start on. Several sound mods work side by side") },
  files: { icon: "folder", label: t("Game files"), place: t("The game's folder"), title: t("Goes over files of the game at the next start. Turn the mod off and the game's own come back") },
  settings: { icon: "settings", label: t("Game settings"), place: t("The game's settings file"), title: t("Adds lines to the game's settings file at the next start. Turn the mod off and they come out again") },
  eff: { icon: "package", label: "EFF", place: t("Endfield Framework's mods folder"), title: t("Made for Endfield Framework (EFF), which loads the mod in the game") },
  reshade: { icon: "palette", label: "ReShade", place: t("Your ReShade presets"), title: t("A ReShade preset. Shows while ReShade is on (Settings, ReShade)") },
};
export const goesTo = (g: Goes) => GOES[g];
