// The words of the skin menu and the key list the game draws itself. The backend draws them into pictures (gacha-core
// live/menu.rs, `Words`) and has no translations, so the window saves them in its language. Owner: INGAME area.
import { settings } from "../../lib/api";
import { lang, t } from "../../lib/i18n";

/** Named as in `Words`. The backend fills `{n}`, always 2 or more. */
export const menuWords = () => ({
  none: t("No skin"),
  gone: t("A mod that's gone"),
  characters: t("Characters"),
  profiles: t("Profiles"),
  // what the keys along the bottom do
  choose: t("choose"),
  show: t("show"),
  open: t("open"),
  switch: t("switch"),
  back: t("characters"),
  close: t("close"),
  hideKeys: t("hide keys"),
  hideThis: t("hide this"),
  // the key list
  hold: t("Hold"),
  options: t("{n} options"),
  moreKeys: t("{n} more keys"),
  noKeys: t("No mod keys for the characters on screen"),
});

/** The pictures follow at the next scan, and all of them when gachamod starts. */
export const saveMenuWords = () => settings.set("menu.words", lang === "en" ? "" : JSON.stringify(menuWords())).catch(() => {});
