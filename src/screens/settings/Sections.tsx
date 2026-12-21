// The panels of Settings, Mods (turning mods on, mod update checks, the trash, and under Advanced settings reloading
// the game, watching the Mods folders, and mods a game update broke), Settings, Downloads, and the Creators and Mods
// for adults panels of Settings, GameBanana. Owner: SETTINGS/AI area.
import { useState } from "react";
import { errorText, library, type GameState } from "../../lib/api";
import { autoReloadPref } from "../../lib/reload";
import { creatorStylesPref, uberstylesPref, supportLinksPref, pref, ratingChoicesPref, reloadAfterChangePref, forgetUnfollowed, setCreatorFlag, setNsfw, useCreators, useNsfw, type CreatorFlag, type CreatorFlags, type NsfwMode } from "../../lib/prefs";
import { RATINGS, adultSetApart, ratingChoice, setRatingChoice, type Rating } from "../../lib/adult";
import { go, useGame, useGames } from "../../lib/store";
import { openProblems } from "../library/problemsPlace";
import { Avatar, Button, Confirm, IconButton, Panel, Segmented, Select, Toggle } from "../../ui/kit";
import { AdultSwitch } from "../browse/AdultSwitch";
import { CreatorLink } from "../../ui/Links";
import { GameBadge } from "../../ui/GameBadge";
import { toast } from "../../ui/toast";
import { autoRescanPref, watchModsPref, enableNewPref, fixesAutoUpdatePref, installAllPartsPref, keepArchivesPref, modUpdateCheckPref, otherServersPref, reviewUnsurePref, trashDaysPref, unsourcedPref, useTrashDays, useUnsourced, type UnsourcedMode } from "./automatic";
import { SetRow, useSetting } from "./parts";
import { MatchGbAdultRow } from "./AccountSection";
import { autoMutePref, fixWarningsPref } from "../../lib/fixes";
import { shuffleOutfits, shuffleWhenPref, type ShuffleWhen } from "../library/shuffle";
import { t, tn } from "../../lib/i18n";
import { gameName, gameShort } from "../../lib/games";

/** "Keys only while the character is on screen" for new installs (the install flow reads it). Same key as
 *  lib/keybinds.ts uses. */
const onScreenOnInstallPref = pref<boolean>("keys.onScreenOnInstall", false, (r) => (r === "1" ? true : r === "0" ? false : undefined), (v) => (v ? "1" : "0"));

// ── mods ──

const SHUFFLE_OPTIONS: Array<{ value: ShuffleWhen; label: string; title: string }> = [
  { value: "off", label: t("Off"), title: t("Outfits change only when you change them") },
  { value: "play", label: t("Each Play"), title: t("New outfits every time you press Play") },
  { value: "day", label: t("Once a day"), title: t("New outfits at the first Play of the day") },
];

function ShuffleRow() {
  const when = shuffleWhenPref.use();
  const game = useGame();
  const [busy, setBusy] = useState(false);
  const now = async () => {
    if (!game) return;
    setBusy(true);
    try { await shuffleOutfits(game.id); } catch (e) { toast(errorText(e), true); } finally { setBusy(false); }
  };
  return (
    <SetRow id="set-shuffle" label={t("Shuffle outfits")} tip={t("For every character with two or more mods, one goes on at random and the others off. Undo puts them back")}>
      <span className="set-shuffle">
        <Segmented<ShuffleWhen> value={when} onChange={(v) => void shuffleWhenPref.set(v, v === "off" ? t("Stopped shuffling outfits") : v === "play" ? t("Shuffling outfits at each Play") : t("Shuffling outfits once a day"))}
          label={t("When to shuffle")} options={SHUFFLE_OPTIONS} size="sm" />
        <Button size="sm" icon="dice" busy={busy} disabled={!game} onClick={() => void now()} title={game ? t("Shuffle {game}'s outfits now", { game: gameShort(game) }) : t("Set up a game first")}>{t("Shuffle now")}</Button>
      </span>
    </SetRow>
  );
}

/** "Reload the game after each change". Also in Settings' In game page and Files and logs, and Switch skins in game. */
export function ReloadAfterChangeSwitch({ size, label }: { size?: "sm"; label?: string }) {
  const on = reloadAfterChangePref.use();
  return <Toggle size={size} label={label} checked={on} title={label ? t("Brings the game to the front and reloads the mods after every change you make in gachamod") : undefined}
    onChange={(v) => void reloadAfterChangePref.set(v, v ? t("The game reloads after each change") : t("Changes wait until you go back to the game"))} />;
}

/** Also on the Downloads page, where installs happen. */
export function EnableNewSwitch({ size, label }: { size?: "sm"; label?: string }) {
  const on = enableNewPref.use();
  return <Toggle size={size} label={label} checked={on} onChange={(v) => void enableNewPref.set(v, v ? t("New mods turn on when they install") : t("New mods stay off until you turn them on"))} />;
}

export function ModsSection() {
  const shown = useGames().filter((g) => g.shown);
  return (
    <Panel title={t("Turning mods on")} icon="mods" id="mods">
      <div className="set-rows">
        <SetRow id="set-enable-new" label={t("Turn on new mods")}
          tip={t("The character's other skin turns off unless that game is set to Keep. Updates keep a mod on or off as it was")}>
          <EnableNewSwitch />
        </SetRow>
        <ShuffleRow />
      </div>
      {shown.length > 0 && (
        <div className="set-pergame one" id="set-pergame">
          <div className="set-pergame-h"><span />
            <span title={t("When you turn on a mod and the character already has another mod on that changes the same parts, like a second outfit. Sub-mods and mods that change other parts, like a hair recolour or a bottom, stay on either way")}>{t("Another skin already on")}</span>
          </div>
          {shown.map((g) => <OneSkin key={g.id} game={g} />)}
        </div>
      )}
    </Panel>
  );
}

/** When the game loads a change: right after it, or per game when you go back to it. */
export function ModsReloadSection() {
  const shown = useGames().filter((g) => g.shown);
  return (
    <Panel title={t("Reloading the game")} icon="refresh" id="mods-reload">
      <div className="set-rows">
        <SetRow id="set-reload-after" label={t("Reload mods after each change")}
          tip={t("Brings the game to the front after every change. Off, gachamod stays in front and the title bar shows Reload in game")}>
          <ReloadAfterChangeSwitch />
        </SetRow>
      </div>
      {shown.length > 0 && (
        <div className="set-pergame one" id="set-pergame-reload">
          <div className="set-pergame-h"><span />
            <span title={t("When you switch back to the game after a change, gachamod reloads the mods there")}>{t("Reload when you go back")}</span>
          </div>
          {shown.map((g) => <ReloadOnBack key={g.id} game={g} />)}
        </div>
      )}
    </Panel>
  );
}

/** Hide, blur or show mods marked for adults. Hide applies to Browse; mods you have always show, blurred. While some
 *  ratings are set apart (Mods for adults by rating), none of the three shows as picked, and picking one sets them all. */
export function AdultSection() {
  const nsfw = useNsfw();
  const apart = adultSetApart(nsfw, ratingChoicesPref.use());
  return (
    <Panel title={t("Mods for adults")} icon="eye" id="adult">
      <div className="set-rows">
        <SetRow id="set-nsfw" label={t("Mods marked for adults")} hint={apart ? t("Set by rating. Picking one here sets them all") : undefined}
          tip={t("Rated for adults on GameBanana, or marked by you. Hide leaves them out of Browse, and mods you have show blurred")}>
          <AdultSwitch size="md" />
        </SetRow>
        <MatchGbAdultRow id="set-gb-adult" />
      </div>
    </Panel>
  );
}

const RATING_OPTIONS: Array<{ value: NsfwMode; label: string; title: string }> = [
  { value: "hide", label: t("Hide"), title: t("Leave mods rated this out of Browse, and blur the ones you have") },
  { value: "blur", label: t("Blur"), title: t("Blur their pictures until you choose to see them") },
  { value: "show", label: t("Show"), title: t("Show them like any other mod") },
];

/** Each of GameBanana's content ratings on its own, like the content settings of a GameBanana account. A mod with
 *  several ratings gets the strictest of them (lib/adult.ts). */
export function AdultRatingsSection() {
  const main = useNsfw();
  const choices = ratingChoicesPref.use();
  const row = (r: Rating) => (
    <SetRow key={r.key} id={`set-rating-${r.key}`} label={r.label} tip={r.about}>
      <Segmented<NsfwMode> size="sm" label={r.label} value={ratingChoice(r.key, main, choices)} onChange={(v) => setRatingChoice(r.key, v)} options={RATING_OPTIONS} />
    </SetRow>
  );
  return (
    <Panel title={t("Mods for adults by rating")} icon="eye" id="adult-ratings">
      <div className="set-rows">{RATINGS.filter((r) => r.adult).map(row)}</div>
      <h3 className="sub-h">{t("Other ratings")}</h3>
      <div className="set-rows">{RATINGS.filter((r) => !r.adult).map(row)}</div>
      {adultSetApart(main, choices) && (
        <Button size="sm" variant="ghost" icon="refresh" title={t("Set every rating for adults back to the main switch")} onClick={() => setNsfw(main)}>
          {t("Use the main switch for all")}
        </Button>
      )}
    </Panel>
  );
}

const ONE_SKIN: Array<{ value: string; label: string; title: string }> = [
  { value: "auto", label: t("Swap"), title: t("Turn the other one off, so two outfits never load at once. For a few seconds the card that went off shows Keep both, which turns it back on, and Shift+click on a switch keeps both on from the start") },
  { value: "0", label: t("Keep both"), title: t("Keep both on. If they change the same parts, the Conflict tag shows which one wins") },
];

function OneSkin({ game }: { game: GameState }) {
  // "ask" and "1" are what older versions saved (a question, and the switch that was here): both swap now
  const [one, setOne] = useSetting(`${game.id}.oneSkin`, "auto");
  return (
    <div className="set-pergame-r">
      <span className="row"><GameBadge game={game} size={24} />{gameName(game)}</span>
      <Segmented size="sm" label={t("{game}: another skin already on", { game: gameName(game) })} value={one === "0" ? "0" : "auto"} onChange={setOne} options={ONE_SKIN} />
    </div>
  );
}

function ReloadOnBack({ game }: { game: GameState }) {
  const auto = autoReloadPref(game.id);
  const on = auto.use();
  return (
    <div className="set-pergame-r">
      <span className="row"><GameBadge game={game} size={24} />{gameName(game)}</span>
      <Toggle size="sm" ariaLabel={t("{game}: reload when you go back", { game: gameName(game) })} checked={on}
        onChange={(v) => void auto.set(v, v ? t("{game} reloads when you go back to it", { game: gameShort(game) }) : t("You press {game}'s reload key yourself", { game: gameShort(game) }))} />
    </div>
  );
}

// ── automatic ──

type BoolPref = typeof modUpdateCheckPref;

function Switch({ p, on, off }: { p: BoolPref; on: string; off: string }) {
  const v = p.use();
  return <Toggle checked={v} onChange={(nv) => void p.set(nv, nv ? on : off)} />;
}

/** What happens to a download and to the mod it installs. */
export function InstallingSection() {
  const keep = keepArchivesPref.use();
  return (
    <Panel title={t("Downloads and installing")} icon="downloads" id="installing">
      <div className="set-rows">
        <SetRow id="set-archives" label={t("Delete downloaded archives")}>
          <Toggle checked={!keep} onChange={(v) => void keepArchivesPref.set(!v, v ? t("Deleting archives after installs") : t("Keeping archives after installs"))} />
        </SetRow>
        <SetRow id="set-all-parts" label={t("Install every mod in an archive")}
          tip={t("Some downloads hold several mods, like a skin and the icons. They install as one mod, and the details let you turn each part on or off")}>
          <Switch p={installAllPartsPref} on={t("Archives with several mods install all of them")} off={t("Asking which mods to install from an archive")} />
        </SetRow>
        <SetRow id="set-other-servers" label={t("Move slow downloads to another server")}
          tip={t("When a GameBanana download stays under 1 MB/s, it carries on from another GameBanana server")}>
          <Switch p={otherServersPref} on={t("Slow downloads move to another server")} off={t("Downloads stay on the server GameBanana picks")} />
        </SetRow>
      </div>
    </Panel>
  );
}

/** What gachamod does with a new mod's files it can't place and with its toggles. */
export function NewModsSection() {
  return (
    <Panel title={t("New mods' files and keys")} icon="key" id="new-mods">
      <div className="set-rows">
        <SetRow id="set-review-unsure" label={t("Ask me to check files gachamod can't place")}
          tip={t("Files with no .ini still go in Mods as they came. This adds a message with a button that shows them")}>
          <Switch p={reviewUnsurePref} on={t("Asking you to check files gachamod can't place")} off={t("Stopped asking about files gachamod can't place")} />
        </SetRow>
        <SetRow id="set-onscreen" label={t("Toggles only while on screen, for new mods")}
          tip={t("A mod's toggles stop working when the character isn't on screen, so two mods can share a key")}>
          <Switch p={onScreenOnInstallPref} on={t("New mods get toggles only while on screen")} off={t("New mods keep their toggles as they are")} />
        </SetRow>
      </div>
    </Panel>
  );
}

/** Whether gachamod looks for new versions of your mods. gachamod's own updates are on About and updates. */
export function AutomaticSection() {
  return (
    <Panel title={t("Mod update checks")} icon="update" id="automatic">
      <div className="set-rows">
        <SetRow id="set-mod-updates" label={t("Check mods for updates")} tip={t("When you open Mods, and every 30 minutes")}>
          <Switch p={modUpdateCheckPref} on={t("Checking mods for updates")} off={t("Stopped checking mods for updates")} />
        </SetRow>
      </div>
    </Panel>
  );
}

/** How gachamod notices mods added, renamed or deleted outside it. Each has a switch. */
export function RescansSection() {
  return (
    <Panel title={t("Watching the Mods folders")} icon="refresh" id="rescans">
      <div className="set-rows">
        <SetRow id="set-watch-mods" label={t("Watch Mods folders for changes")}
          tip={t("Mods you add, rename, or delete in Explorer or another mod manager show up at once")}>
          <Switch p={watchModsPref} on={t("Watching Mods folders for changes")} off={t("Stopped watching Mods folders")} />
        </SetRow>
        <SetRow id="set-rescan" label={t("Rescan mods when Mods opens")}
          tip={t("Finds mods you added to the folder by hand. While Mods folders are watched, this runs only the first time Mods opens after gachamod starts")}>
          <Switch p={autoRescanPref} on={t("Rescanning mods automatically")} off={t("Stopped rescanning mods automatically")} />
        </SetRow>
      </div>
    </Panel>
  );
}

/** Fixers and warnings for mods a game update broke. Fixes on Mods' Problems tab shows the same two. */
export function BrokenModsSection() {
  return (
    <Panel title={t("Mods a game update broke")} icon="wand" id="broken-mods">
      <div className="set-rows">
        <SetRow id="set-fix-updates" label={t("Look for new mod fixers")}
          tip={t("When a game update breaks mods, people post fixer tools on GameBanana. Fixes in Mods › Problems checks for new ones (at most once an hour) and lists them. Nothing is downloaded")}>
          <Switch p={fixesAutoUpdatePref} on={t("Looking for new mod fixers")} off={t("Stopped looking for new mod fixers")} />
        </SetRow>
        <SetRow id="set-fix-warn" label={t("Warn about broken mods")}
          tip={t("Same as Mute in Mods › Problems › Fixes. Off hides the warnings, and nothing changes in the mods")}>
          <Switch p={fixWarningsPref} on={t("Showing the broken mod warnings")} off={t("Muted the broken mod warnings")} />
        </SetRow>
        <SetRow id="set-fix-automute" label={t("Turn off mods that need their author")}
          tip={t("Mods that no fixer can repair turn off and stop warning, without asking. Undo turns them back on")}>
          <Switch p={autoMutePref} on={t("Turning off mods that need their author")} off={t("Listing mods that need their author again")} />
        </SetRow>
        <SetRow label={t("Fixes")}>
          <Button size="sm" icon="wand" onClick={() => openProblems("fixes")} title={t("Opens Mods › Problems › Fixes")}>{t("Open Fixes")}</Button>
        </SetRow>
      </div>
    </Panel>
  );
}

// ── storage ──

const DAY_OPTIONS = [1, 3, 7, 14, 30, 90, 365];

const UNSOURCED_OPTIONS: Array<{ value: UnsourcedMode; label: string }> = [
  { value: "ask", label: t("Ask each time") },
  { value: "recycle", label: t("Move to Recycle Bin") },
  { value: "delete", label: t("Delete for good") },
];

export function StorageSection() {
  const days = useTrashDays();
  const unsourced = useUnsourced();
  const [ask, setAsk] = useState<{ days: number; count: number } | null>(null);
  const opts = (DAY_OPTIONS.includes(days) || days === 0 ? DAY_OPTIONS : [...DAY_OPTIONS, days].sort((a, b) => a - b))
    .map((d) => ({ value: String(d), label: tn(d, "{n} day", "{n} days") }));

  const save = (d: number) => void trashDaysPref.set(d, d ? tn(d, "Removed mods keep their files {n} day", "Removed mods keep their files {n} days") : t("Removed mods' files are deleted right away"));
  const choose = async (d: number) => {
    if (d >= days) { save(d); return; }
    // fewer days deletes files that are past the new limit, which can't be undone: say how many first
    try {
      const now = Date.now() / 1000;
      const count = (await library.archive(null)).filter((e) => e.trashId !== null && e.removedAt + d * 86400 < now).length;
      if (count) setAsk({ days: d, count }); else save(d);
    } catch (e) { toast(errorText(e), true); }
  };

  return (
    <Panel title={t("Trash and removed mods")} icon="archive" id="storage">
      <div className="set-rows">
        <SetRow id="set-trash-days" label={t("Keep removed mods' files")}
          tip={days
            ? t("Removed mods stay on your PC for a while so Put back works without downloading. Mods, Trash keeps their GameBanana link either way")
            : t("Off: removing a mod deletes the files. Mods, Trash keeps the GameBanana link and settings so you can download it again")}>
          <span className="set-inline">
            <Button size="sm" variant="ghost" icon="trash" onClick={() => go({ view: "library", tab: "archive" })} title={t("Opens Mods > Trash")}>{t("Open Trash")}</Button>
            {days > 0 && <Select value={String(days)} onChange={(v) => void choose(Number(v))} options={opts} />}
            <Toggle checked={days > 0} onChange={(v) => void choose(v ? 14 : 0)} />
          </span>
        </SetRow>
        <SetRow id="set-trash-unsourced" label={t("Deleting a mod that isn't on GameBanana")}
          tip={t("Used by Delete and Empty trash in Mods, Trash. Files that leave the trash by themselves go to the Recycle Bin unless this is Delete for good")}>
          <Select value={unsourced} onChange={(v) => void unsourcedPref.set(v)} options={UNSOURCED_OPTIONS} />
        </SetRow>
        <SetRow label={t("Disk space")}>
          <Button size="sm" icon="box" onClick={() => go({ view: "settings", section: "disk" })} title={t("Opens Settings > Storage")}>{t("View storage")}</Button>
        </SetRow>
      </div>
      {ask && (
        <Confirm title={t("Delete files now?")} yes={t("Delete files")} danger onClose={() => setAsk(null)} onYes={() => save(ask.days)}>
          {tn(ask.count, "{n} removed mod is older than that, so the files go now. Each one's GameBanana link stays in Mods, Trash.", "{n} removed mods are older than that, so their files go now. Each one's GameBanana link stays in Mods, Trash.")}
        </Confirm>
      )}
    </Panel>
  );
}

// ── creators ──

const LISTS: Array<{ flag: CreatorFlag; title: string; remove: string; tip: string }> = [
  { flag: "prio", title: t("Prioritized"), remove: t("Stop prioritizing"), tip: t("Their mods come first in Browse and always count as trending") },
  { flag: "fav", title: t("Favourites"), remove: t("Remove from favourites"), tip: t("Listed first among your creators") },
  { flag: "sub", title: t("Following"), remove: t("Stop following"), tip: t("Their new mods show on Home") },
  { flag: "blocked", title: t("Blocked"), remove: t("Unblock"), tip: t("Their mods never show") },
];

export function CreatorsSection() {
  const all = useCreators();
  const list = Object.values(all);
  // the last ones you stopped following, newest first (lib/prefs.ts keeps 20), to follow again
  const left = list.filter((c) => c.unfollowed && !c.sub && !c.blocked).sort((a, b) => (b.unfollowed ?? 0) - (a.unfollowed ?? 0));
  const any = left.length > 0 || LISTS.some((l) => list.some((c) => c[l.flag]));
  return (
    <Panel title={t("Creators")} icon="user" id="creators">
      <div className="set-rows">
        <SetRow id="set-creator-styles" label={t("Name styles from GameBanana")}
          tip={t("Creator names use the colour, font, and glow they set on GameBanana")}>
          <Switch p={creatorStylesPref} on={t("Showing creators' name styles")} off={t("Stopped showing creators' name styles")} />
        </SetRow>
        <SetRow id="set-uberstyles" label={t("Uberstyles on creator pages")}
          tip={t("A creator's page uses the colours and background of the Uberstyle on their GameBanana profile")}>
          <Switch p={uberstylesPref} on={t("Showing Uberstyles")} off={t("Stopped showing Uberstyles")} />
        </SetRow>
        <SetRow id="set-support-links" label={t("Creator support links")}
          tip={t("Shows a creator's Patreon, Ko-fi, or other support pages at the top of their page and by their name on their mods. They come from their GameBanana profile and mod descriptions")}>
          <Switch p={supportLinksPref} on={t("Showing support links")} off={t("Stopped showing support links")} />
        </SetRow>
      </div>
      {!any && <p className="hint">{t("Right-click a creator's name anywhere to follow, favourite, prioritize, or block them.")}</p>}
      {LISTS.map((l) => {
        const people = list.filter((c) => c[l.flag]).sort((a, b) => a.name.localeCompare(b.name));
        if (!people.length) return null;
        return (
          <div key={l.flag} className="set-creators" id={`set-creators-${l.flag}`}>
            <h3 className="sub-h" title={l.tip}>{l.title} <span className="muted">{people.length}</span></h3>
            <div className="set-creator-list">
              {people.map((c) => <CreatorRow key={c.id} c={c} flag={l.flag} remove={l.remove} />)}
            </div>
          </div>
        );
      })}
      {left.length > 0 && (
        <div className="set-creators" id="set-creators-unfollowed">
          <h3 className="sub-h" title={t("Creators you stopped following, newest first")}>{t("Stopped following")} <span className="muted">{left.length}</span></h3>
          <div className="set-creator-list">
            {left.map((c) => (
              <div key={c.id} className="set-creator">
                <Avatar src={c.avatar} name={c.name} size={28} />
                <CreatorLink id={c.id} name={c.name} className="grow" />
                <Button size="sm" icon="feed" title={t("Their new mods show on Home")} onClick={() => setCreatorFlag(c, "sub", true, true)}>{t("Follow again")}</Button>
                <IconButton size="sm" icon="x" label={t("{action}: {creator}", { action: t("Remove from this list"), creator: c.name })} onClick={() => forgetUnfollowed(c)} />
              </div>
            ))}
          </div>
        </div>
      )}
    </Panel>
  );
}

function CreatorRow({ c, flag, remove }: { c: CreatorFlags; flag: CreatorFlag; remove: string }) {
  return (
    <div className="set-creator">
      <Avatar src={c.avatar} name={c.name} size={28} />
      <CreatorLink id={c.id} name={c.name} className="grow" />
      <IconButton size="sm" icon="x" label={t("{action}: {creator}", { action: remove, creator: c.name })} onClick={() => setCreatorFlag(c, flag, false, true)} />
    </div>
  );
}
