// Browse's panel in Settings, GameBanana: the banner at the top of Browse. The same switch sits in Browse's Filters,
// and the banner's own Not interested turns it off, with a toast that links back to this row (lib/where.ts,
// where.browseBanner, has the row's id and the way here; keep it in step when the row or panel moves). The switches
// change it quietly, since they show the new state themselves. Owner: BROWSE area.
import { Panel, Toggle } from "../../ui/kit";
import { SetRow } from "../settings/parts";
import { bannerPref } from "./bannerPicks";
import { canTranslate, translatePref } from "../../lib/translate";
import { t } from "../../lib/i18n";

export function BrowseSection() {
  const translate = translatePref.use();
  return (
    <Panel title={t("Browse")} icon="browse" id="browse">
      <div className="set-rows">
        <SetRow id="set-browse-banner" label={t("Banner at the top of Browse")}
          tip={t("Trending mods and the mod of the day, shown when nothing is searched or filtered")}>
          <BannerSwitch />
        </SetRow>
        {canTranslate() && (
          <SetRow id="set-translate" label={t("Translate mod pages")}
            tip={t("Descriptions, toggles, files, comments, and names in another language, in yours. The translating happens on this PC, so nothing is sent anywhere. A language downloads once")}>
            <Toggle checked={translate} onChange={(v) => void translatePref.set(v, v ? t("Mod pages are translated") : t("Mod pages stay in the author's language"))} />
          </SetRow>
        )}
      </div>
    </Panel>
  );
}

/** The banner's on/off switch. `label` and `title` for a place without a settings row (Browse's Filters). */
export function BannerSwitch({ label, title, size }: { label?: string; title?: string; size?: "sm" }) {
  const on = bannerPref.use();
  return (
    <Toggle size={size} checked={on} label={label} title={title}
      onChange={(v) => void bannerPref.set(v, v ? t("Showing the Browse banner") : t("Hid the Browse banner"))} />
  );
}
