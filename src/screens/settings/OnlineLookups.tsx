// Settings, Feedback and privacy, Online lookups: the requests gachamod makes by itself to sites other than
// GameBanana's mod lists (App Store icons, game wiki portraits, the daily character list, the remote game data,
// extension lists, the hand-picked mods for the mod of the day, the supporters list), each with a switch, who is asked and what is sent. Every one is on until
// turned off. The same switches show where they are used (Extensions, Fun extras) and share one state.
// Owner: SETTINGS/AI area.
import { handPicksPref } from "../browse/bannerPicks";
import { onlineCharactersPref, onlineExtensionsPref, onlineGameDataPref, onlinePicturesPref, onlineSupportersPref } from "../../lib/prefs";
import { refreshGameData } from "../../lib/remoteGames";
import { go } from "../../lib/store";
import { t } from "../../lib/i18n";
import { Button, Panel, Toggle } from "../../ui/kit";
import { SetRow } from "./parts";

export function OnlineLookupsSection() {
  const pictures = onlinePicturesPref.use();
  const characters = onlineCharactersPref.use();
  const motd = handPicksPref.use();
  const gameData = onlineGameDataPref.use();
  const supporters = onlineSupportersPref.use();
  return (
    <Panel title={t("Online lookups")} icon="web" id="lookups">
      <div className="set-rows">
        <p className="hint set-note">
          {t("Each site sees your IP address like any web page does. No mod names, file paths, or account details are sent.")}
        </p>
        <SetRow id="set-lookups-pictures" label={t("Sharp icons and portraits")}
          tip={t("Asks the App Store (itunes.apple.com) for each game's icon, sending the game's App Store number, and the game's community wiki (such as genshin-impact.fandom.com) for character portraits, sending character names. Off: games without a known folder show a lettered badge and characters use GameBanana's small icons. Pictures already saved still show")}>
          <Toggle checked={pictures} onChange={(v) => void onlinePicturesPref.set(v, v ? t("Turned on icon and portrait lookups") : t("Turned off icon and portrait lookups"))} />
        </SetRow>
        <SetRow id="set-lookups-characters" label={t("Refresh character lists")}
          tip={t("When a game opens, copies the game's character names and icons from GameBanana, at most once a day. Nothing is sent but the request. Off: that daily refresh stops. The Characters page, Browse, and Home still ask GameBanana for the list when you open them")}>
          <Toggle checked={characters} onChange={(v) => void onlineCharactersPref.set(v, v ? t("Turned on character list refresh") : t("Turned off character list refresh"))} />
        </SetRow>
        <SetRow id="set-lookups-gamedata" label={t("Game data")}
          tip={t("Reads a small file from GitHub (raw.githubusercontent.com) when gachamod starts, at most every 6 hours. It tells gachamod where a new game like Petit Planet has a GameBanana page and a mod loader as soon as they exist, without waiting for a gachamod update. Nothing is sent but the request. Off: games keep what this version of gachamod knows")}>
          <Toggle checked={gameData} onChange={(v) => {
            void onlineGameDataPref.set(v, v ? t("Turned on game data") : t("Turned off game data"));
            if (v) void refreshGameData(true);
          }} />
        </SetRow>
        <ExtensionListsRow id="set-lookups-extensions" />
        <SetRow id="set-lookups-motd" label={t("Mod of the day")}
          tip={t("Reads my list of picked mods from GitHub (raw.githubusercontent.com) once a day, for the Mod of the day in Browse's banner. Nothing is sent but the request. Off: nothing is read and the banner shows a pick from GameBanana instead")}>
          <Toggle checked={motd} onChange={(v) => void handPicksPref.set(v, v ? t("Mod of the day: picked by me") : t("Mod of the day: picked from GameBanana"))} />
        </SetRow>
        <SetRow id="set-lookups-supporters" label={t("Supporters list")}
          tip={t("Reads my list of supporters from GitHub (raw.githubusercontent.com) once a day, for the About page. Nothing is sent but the request. Off: the About page shows the list this version shipped with")}>
          <Toggle checked={supporters} onChange={(v) => void onlineSupportersPref.set(v, v ? t("Turned on the supporters list") : t("Turned off the supporters list"))} />
        </SetRow>
        <div className="set-note row">
          <span className="hint">{t("Checks for new versions of gachamod and your mods have their own switches")}</span>
          <Button size="sm" variant="ghost" onClick={() => go({ view: "settings", section: "automatic" })} title={t("Opens Mod update checks")}>{t("Update checks")}</Button>
        </div>
      </div>
    </Panel>
  );
}

/** Fetching the extension lists when Extensions opens. Shown here and under Extensions, one state. `id` differs per
 *  place so each row can be a route and a search result. */
export function ExtensionListsRow({ id }: { id: string }) {
  const on = onlineExtensionsPref.use();
  return (
    <SetRow id={id} label={t("Check extension lists when Extensions opens")}
      tip={t("Fetches gachamod's list and any list you added from their web addresses (GitHub, unless you added another site), and keeps each for 6 hours. Nothing is sent but the request. Off: only the Check the lists again button on Extensions fetches them")}>
      <Toggle checked={on} onChange={(v) => void onlineExtensionsPref.set(v, v ? t("Turned on extension list checks") : t("Turned off extension list checks"))} />
    </SetRow>
  );
}
