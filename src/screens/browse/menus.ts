// Right-click menus for GameBanana mods ("gbmod") and GameBanana members ("creator"), the same on every screen.
// Registered once, when the app loads OnlineOverlays. Owner: BROWSE area.
import { imageToCover, type GbCard } from "../../lib/gamebanana";
import { setCreatorFlag, adultPresetOf, creatorOf, hideMod, hiddenModsPref, setAdultPreset, type HiddenPic } from "../../lib/prefs";
import { isAdult } from "../../lib/adult";
import { traitsOf } from "../../lib/recommend";
import { ADULT_PRESETS, nsfwTip } from "./AdultSwitch";
import { allGames, currentRoute, go } from "../../lib/store";
import { showInMods } from "../library/reveal";
import { onCharacterPage } from "../../lib/here";
import { rare, registerMenu, type MenuEntry } from "../../ui/ContextMenu";
import { flagCreator, installLatest, openCreator, openExternal, wantFiles, withCreator } from "./actions";
import { copyLink, copyModLink, copyModName, gbMemberUrl, gbModUrl } from "./links";
import { gbOutfitItem, setOn } from "../library/actions";
import { libIndexNow, openBrowse, openGbMod } from "./state";
import { activeFor, openVariantPicker } from "./cardQueue";
import { getQueue } from "./useQueue";
import { t } from "../../lib/i18n";
import { accountState, isLiked, toggleLike } from "../../lib/account";
import type { SupportLink } from "../../lib/creatorSupport";
import { supportItems } from "./SupportLinks";

/** The small picture the list of hidden mods shows. */
const hiddenPic = (card: GbCard): HiddenPic | null => { const src = imageToCover(card.image, 112, 70); return src ? { src, nsfw: isAdult(card) } : null; };

/** Not interested: the mod goes from Browse and For you, which then picks fewer like it. */
export const notInterested = (card: GbCard, gbGameId: number | undefined) =>
  void hideMod(card.id, card.name, true, hiddenPic(card), traitsOf(card, card.game?.id ?? gbGameId ?? 0));

/** The quick choices as menu items (checked on the current one, none while ratings are set one by one in Settings). */
export function nsfwItems(): MenuEntry[] {
  const cur = adultPresetOf();
  return ADULT_PRESETS.map(([v, label]) => ({ label, title: nsfwTip(v), checked: cur === v, onClick: () => setAdultPreset(v, true) }));
}

/** A creator's items: their page, follow, favourite, prioritize, block. The creator page's buttons use the same names.
 *  `gone`: GameBanana no longer has the member, so Follow and Prioritize only show to turn them off. */
/** `uber`: the page is wearing the member's Uberstyle, so the menu offers its setting. `page`: the menu is on the
 *  creator's page, whose buttons show the new state, so the changes don't toast (Block does anyway). */
export function creatorItems(c: { id?: number | null; name: string; avatar?: string | null; modId?: number | null }, opts: { gone?: boolean; uber?: boolean; page?: boolean; support?: SupportLink[] } = {}): MenuEntry[] {
  const f = creatorOf(c.id);
  const say = !opts.page;
  const here = currentRoute();
  // on their page already: the mods of theirs you have, in Mods
  const onPage = opts.page || (here.view === "browse" && !!c.id && here.user === c.id);
  const copy = c.id ? { label: t("Copy link to this creator"), icon: "link" as const, keys: onPage ? "Ctrl+Shift+C" : undefined, onClick: () => copyLink(gbMemberUrl(c.id!)) } : null;
  return [
    // on their page the link comes first, as on a mod's page
    onPage ? copy : null,
    onPage ? "-" : null,
    onPage
      ? { label: t("View in Mods"), icon: "mods", title: t("Searches your mods for {name}", { name: c.name }), onClick: () => go({ view: "library", search: c.name }) }
      : { label: t("View creator"), icon: "user", title: t("Their mods in this game first, then other games"), onClick: () => void withCreator(c, (r) => openCreator(r.id)) },
    supportItems(opts.support ?? [], c.name),
    "-",
    opts.gone && !f?.sub ? null : { label: t("Follow"), icon: "feed", checked: !!f?.sub, title: t("Their new mods show on Home"), onClick: () => flagCreator(c, "sub", !f?.sub, say) },
    c.id ? { label: t("Open on GameBanana"), icon: "external", onClick: () => openExternal(`https://gamebanana.com/members/${c.id}`) } : null,
    ...rare(
      { label: t("Favourite"), icon: "star", checked: !!f?.fav, title: t("Listed first among your creators"), onClick: () => flagCreator(c, "fav", !f?.fav, say) },
      opts.gone && !f?.prio ? null : { label: t("Prioritize"), icon: "crown", checked: !!f?.prio, title: t("Their mods come first in Browse and always count as trending"), onClick: () => flagCreator(c, "prio", !f?.prio, say) },
      opts.uber ? { label: t("Uberstyle settings"), icon: "palette", title: t("Opens the switch for Uberstyles on creator pages"), onClick: () => go({ view: "settings", section: "set-uberstyles" }) } : null,
      onPage ? null : copy,
    ),
    "-",
    f?.blocked
      ? { label: t("Unblock"), icon: "block", onClick: () => flagCreator(c, "blocked", false, say) }
      : { label: t("Block"), icon: "block", danger: true, title: t("Hide their mods everywhere (Undo in the toast)"), onClick: () => flagCreator(c, "blocked", true, say) },
  ];
}

/** `inDrawer`: for the mod's own page, which already shows its details, its files and a GameBanana button.
 *  `support`: the creator's support pages, when the page has looked them up. */
export function gbModItems(game: Parameters<typeof libIndexNow>[0], card: GbCard, inDrawer = false, support: SupportLink[] = []): MenuEntry[] {
  const idx = libIndexNow(game);
  const inst = idx.byMod.get(card.id);
  const arch = idx.archived.get(card.id);
  const upd = inst?.find((m) => m.updateAvailable);
  const hidden = hiddenModsPref.get().includes(card.id);
  const c = card.submitter;
  // a mod for a game other than the one it would install into (a creator's other games) can't be installed from here
  const g = allGames().find((x) => x.id === game);
  const foreign = !!(card.game && g && card.game.id !== g.gamebananaId);
  const on = !!inst?.some((m) => m.enabled);
  // the card or the mod page the menu came from shows the download, so no toast for it
  const latest = (replaces?: string, archived = false) => void installLatest(game, card.id, replaces, archived, false);
  // already in the download queue: it isn't offered again, the menu says where it is instead
  const q = foreign ? undefined : activeFor(getQueue().items, game, card.id);
  // GameBanana has no like on the member's own mod
  const me = accountState().user;
  const own = !!me && c?.id === me.id;
  return [
    copyModLink(card.url || gbModUrl(card.id), inDrawer),
    copyModName(card.name),
    "-",
    foreign || !inst?.[0] ? null : on
      ? { label: t("Turn off"), icon: "power", onClick: () => void setOn(game, inst.filter((m) => m.enabled), false) }
      : { label: t("Turn on"), icon: "power", onClick: () => void setOn(game, [inst[0]!], true) },
    foreign ? null
      : q?.state === "needsChoice" ? { label: q.home ? t("Pick the mod") : t("Pick parts"), icon: "layers", title: q.home ? t("This goes into one of your mods. Pick which one") : t("The file holds several mods. Pick which to install"), onClick: () => openVariantPicker(q.id) }
      : q ? { label: t("Show in Downloads"), icon: "downloads", title: q.state === "installing" ? t("Installing it now") : q.state === "waiting" ? t("Waiting for the downloads before it") : t("Downloading it now"), onClick: () => go("downloads") }
      : upd ? { label: t("Update"), icon: "update", title: t("Download the newest file. Options, tags, and on/off state stay"), onClick: () => latest(upd.id) }
      : inst?.[0] ? null
      : arch ? { label: t("Reinstall"), icon: "install", title: t("Download it again. Your settings for it come back"), onClick: () => latest(undefined, true) }
      : { label: t("Install latest"), icon: "install", title: t("Download and install the newest file"), onClick: () => latest() },
    foreign || !inst?.[0] ? null : { label: t("Show in Mods"), icon: "mods", onClick: () => showInMods(game, inst[0]!) },
    // the mod page has its own heart
    foreign || inDrawer || !inst?.[0] || own ? null : { label: t("Like on GameBanana"), icon: "heart", checked: isLiked(card.id), keys: "L",
      title: c ? t("Likes show {creator} that people use it", { creator: c.name }) : undefined, onClick: () => void toggleLike(card.id, card.name) },
    "-",
    // on the character's page already (its Online tab lists these): their mods in Browse
    card.character && onCharacterPage(card.character)
      ? { label: t("View in Browse"), icon: "browse", title: t("Opens Browse with only {name}'s mods", { name: card.character }), onClick: () => go({ view: "browse", character: card.character! }) }
    : card.character ? { label: t("{name}'s page", { name: card.character }), icon: "characters", onClick: () => go({ view: "library", character: card.character! }) }
      : card.category ? { label: t("Browse {name} mods", { name: card.category.name }), icon: "browse", onClick: () => openBrowse(game, { category: card.category! }) }
      : null,
    inDrawer ? null : { label: t("Open on GameBanana"), icon: "external", onClick: () => openExternal(card.url) },
    "-",
    ...rare(
      // a click on the card does it
      inDrawer ? null : { label: t("Open details"), icon: "info", onClick: () => openGbMod(card.id) },
      foreign || upd || q || !inst?.[0] ? null : { label: t("Install again"), icon: "refresh", title: t("Download the newest file and replace the installed copy"), onClick: () => latest(inst[0]!.id) },
      foreign || inDrawer ? null : { label: t("Choose a file"), icon: "file", onClick: () => { wantFiles(); openGbMod(card.id); } },
      c ? { label: c.name, img: c.avatar, icon: "user", items: creatorItems({ ...c, modId: card.id }, { support }) } : null,
      foreign ? null : gbOutfitItem(game, card.character, card.name),
      isAdult(card) ? { label: t("Mods for adults"), icon: "eye", items: nsfwItems() } : null,
    ),
    "-",
    hidden
      ? { label: t("Show in Browse again"), icon: "eye", onClick: () => hideMod(card.id, card.name, false) }
      : { label: t("Not interested"), icon: "hide", title: t("Hides this mod and shows fewer like it in For you (Undo in the toast)"), onClick: () => notInterested(card, g?.gamebananaId) },
    !hidden && !!c?.id && !own && !creatorOf(c.id)?.blocked && { label: t("Hide mods from {name}", { name: c.name }), icon: "hide", title: t("Hides all their mods in Browse and For you (Undo in the toast)"),
      onClick: () => setCreatorFlag({ id: c.id!, name: c.name, avatar: c.avatar }, "blocked", true, true, true) },
  ];
}

let done = false;
export function registerBrowseMenus() {
  if (done) return;
  done = true;
  registerMenu("gbmod", ({ game, card }) => gbModItems(game, card));
  registerMenu("creator", (c) => creatorItems(c));
}
