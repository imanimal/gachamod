// Where to change something back later. Undo only lasts as long as its toast, so a change that can be undone says
// where to change it back: the Undo toast ends with that place as a link ("Hid the Browse banner. Settings ›
// GameBanana › Browse"), and clicking it opens it. lib/history.ts record() and lib/prefs.ts pref.set() take a place;
// ui/toast.tsx draws it. settingPlace() names a Settings row the way Settings does (screens/settings/settingsSearch.ts
// hands that over when it loads, so nothing here imports the Settings screen), and the words follow the row if it
// moves. Owner: skeleton.
import { go } from "./store";
import { t } from "./i18n";

export interface Place {
  /** The way there, in the user's language: "Settings › GameBanana › Browse". */
  text: string;
  /** Opens it, on the setting or list itself when there is one. */
  open: () => void;
  /** The link's hover tip. */
  tip: string;
}

/** A place that isn't a settings row: "Home › Customise Home", "Mods › Problems › Ignored". */
export const place = (text: string, open: () => void, tip = t("Open it")): Place => ({ text, open, tip });

/** "Settings › GameBanana › Browse". */
export const placeText = (p: Place) => p.text;

let pathOf: ((row: string) => string) | null = null;
/** settingsSearch.ts says how to name a settings row's place: "Settings › GameBanana › Browse". */
export function nameSettingRows(f: (row: string) => string) { pathOf = f; }

/** Where a Settings row is, opening the row itself: settingPlace("set-browse-banner"). The words are worked out when
 *  it's called. */
export const settingPlace = (row: string): Place => ({
  text: pathOf?.(row) ?? t("Settings"),
  open: () => go({ view: "settings", section: row }),
  tip: t("Open this setting"),
});
