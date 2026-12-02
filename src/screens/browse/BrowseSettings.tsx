// Browse's panel in Settings, GameBanana: the banner at the top of Browse. The same switch sits in Browse's Filters,
// and the banner's own Not interested turns it off, with a toast that links back to this row (lib/where.ts,
// where.browseBanner, has the row's id and the way here; keep it in step when the row or panel moves). The switches
// change it quietly, since they show the new state themselves. Owner: BROWSE area.
import { Panel, Toggle } from "../../ui/kit";
import { SetRow } from "../settings/parts";
import { bannerPref } from "./bannerPicks";
import { t } from "../../lib/i18n";

export function BrowseSection() {
  return (
    <Panel title={t("Browse")} icon="browse" id="browse">
      <div className="set-rows">
        <SetRow id="set-browse-banner" label={t("Banner at the top of Browse")}
          hint={t("Mods trending on GameBanana, then the mod of the day, above the list when nothing is searched or filtered")}>
          <BannerSwitch />
        </SetRow>
      </div>
    </Panel>
  );
}

/** The banner's on/off switch. `label` and `hint` for a place without a settings row (Browse's Filters). */
export function BannerSwitch({ label, hint, size }: { label?: string; hint?: string; size?: "sm" }) {
  const on = bannerPref.use();
  return (
    <Toggle size={size} checked={on} label={label} hint={hint}
      onChange={(v) => void bannerPref.set(v, v ? t("Showing the Browse banner") : t("Hid the Browse banner"))} />
  );
}
