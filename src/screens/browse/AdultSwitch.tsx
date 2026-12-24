// The quick choices for mods for adults (Hide all, Hide nudity, Blur, Show), one switch for Browse's filters, the
// drawers, Home, Settings and the first start. Its own file with few imports, so any screen can show it without
// pulling in Browse. lib/adult.ts has what each rating does. Owner: BROWSE area.
import { adultPresetOf, ratingChoicesPref, setAdultPreset, useNsfw, type AdultPreset } from "../../lib/prefs";
import { Segmented } from "../../ui/kit";
import { t } from "../../lib/i18n";

/** Value, label and hover tip of each quick choice, the same in every switch, menu and command. */
export const ADULT_PRESETS: ReadonlyArray<[AdultPreset, string, string]> = [
  ["hide", t("Hide all"), t("Leave every mod for adults out of Browse, from swimsuits to nudity, and show the ones you have without a picture")],
  ["nudity", t("Hide nudity"), t("Leave out mods with nudity or sexual content, and show the rest, like swimsuits")],
  ["blur", t("Blur"), t("Blur the pictures of mods for adults until you open them")],
  ["show", t("Show"), t("Show mods for adults like any other mod")],
];

/** The hover tip for a quick choice. */
export const nsfwTip = (v: AdultPreset) => ADULT_PRESETS.find((x) => x[0] === v)![2];

/** The app-wide setting, with Undo. While ratings are set one by one in Settings in a way none of the choices
 *  matches, none is picked. */
export function AdultSwitch({ size = "sm" }: { size?: "sm" | "md" }) {
  const cur = adultPresetOf(useNsfw(), ratingChoicesPref.use());
  return (
    <Segmented<AdultPreset | "custom"> label={t("Mods for adults")} size={size} value={cur} onChange={(v) => { if (v !== "custom") setAdultPreset(v); }}
      options={ADULT_PRESETS.map(([value, label, title]) => ({ value, label, title }))} />
  );
}
