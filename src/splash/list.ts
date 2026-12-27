// The intros by name. Owner: SHELL area.
import { t } from "../lib/i18n";

/** Every intro by name, for Settings. Each theme with one shares its id. */
export const INTRO_LIST: Array<{ id: string; name: string }> = [
  { id: "zzz", name: t("New Eridu") }, { id: "gi", name: t("Teyvat") },
  { id: "hsr", name: t("Astral Express") }, { id: "ww", name: t("Solaris") },
  { id: "ef", name: t("Talos-II") }, { id: "pp", name: t("Starsea") },
  { id: "hi3", name: t("Hyperion") }, { id: "sp", name: t("Silvernia") }, { id: "nte", name: t("Hethereau") }, { id: "dot", name: t("Dot Matrix") },
  { id: "default", name: t("Default") }, { id: "plain", name: t("Fade") },
];
