// The right-click menus for an installed mod and for a character (the same everywhere they show), and the global
// search's characters and installed mods. Imported once by the Mods screen so they register at start.
// Owner: LIBRARY area.
import { errorText, library, settings, type GameId, type ModEntry } from "../../lib/api";
import { removeWords } from "../settings/automatic";
import { fixerName, fixingNow, gameFixer, onlyWrong, votesLine, type ModHealth } from "../../lib/fixes";
import { charNoun, loadsItself } from "../../lib/games";
import { holdMods, holdOn, holdsNow, releaseMods } from "../../lib/holds";
import { unmute } from "../tools/deadEnds";
import { portraitNow } from "../../lib/portraits";
import { registerCommands, scoreCommand, type Command } from "../../lib/search";
import { closeRoute, currentGame, currentRoute, go, onApp } from "../../lib/store";
import { onCharacterPage } from "../../lib/here";
import { held } from "../../lib/tauri";
import { menuFor, rare, registerMenu, type MenuEntry } from "../../ui/ContextMenu";
import { isOwned, toggleOwned } from "../characters/owned";
import { characterNames, isCharHidden, rosterViewPref, setCharHidden } from "../characters/roster";
import {
  cachedProfiles, checkForUpdates, combineMods, exportMods, fixForUpdate, runGameFixer, getUpdates, keysOnlyOnScreen, openDetails,
  noAutoFixTip, openCharacterFolder, openFolder, openModPage, openOnGb, previewFromGb, resetPreview, setFavourite, setInProfile, setNoAutoFix, setOn, setOutfit, setParent, showOutfitMods, trashMods, updateDue,
  warmProfiles,
} from "./actions";
import { queuedNow } from "../browse/cardQueue";
import { findOnline, unlinkPage } from "../browse/findPage";
import { copyModName } from "../browse/links";
import { askLib } from "./LibDialogs";
import { startRename } from "./renaming";
import { listsMod, showInMods } from "./reveal";
import { overlappingAll } from "./overlap";
import { liveCharacterOf, liveShownInstead } from "../ingame/data";
import { changeStates, onPublish } from "./data";
import { dismissToast, retoast, toast } from "../../ui/toast";
import { stops, t, tn } from "../../lib/i18n";
import { USUAL_LOOK, modOutfit, outfitsOf } from "../../lib/outfits";
import { characterMenuItems, modMenuItems } from "../extensions/menus";
import { copyShareCode } from "../modtools/shareCode";

// what the mod screens saw last, so menus opened anywhere know a mod's health and a character's mods
const lastHealth = new Map<GameId, Map<string, ModHealth>>();
const lastMods = new Map<GameId, ModEntry[]>();
export function noteLibrary(game: GameId, mods: ModEntry[] | null, health?: Map<string, ModHealth>) {
  if (mods) lastMods.set(game, mods);
  if (health) lastHealth.set(game, health);
}
export const healthOf = (game: GameId, id: string) => lastHealth.get(game)?.get(id);
/** A mod as the mod screens saw it last, for menus opened elsewhere (the Problems tab's rows). Undefined before they've loaded. */
export const knownMod = (game: GameId, id: string) => lastMods.get(game)?.find((m) => m.id === id);

/** A hash swap fixes it, or a fixer gachamod gets and runs. */
export const isBroken = (h: ModHealth | undefined) => h?.status === "broken" || (h?.status === "unfixable" && !!h.tool);

/** Get every update of a game's mods from anywhere (the sidebar's menu, the search), with a toast while GameBanana is
 *  asked for the files. Opens Downloads when all of them are going already. */
export async function updateAll(game: GameId) {
  const finding = t("Finding files");
  let waitId = 0;
  let hold = 0;
  try {
    const queued = queuedNow(game);
    const due = (await library.list(game)).filter((m) => updateDue(m, queued));
    if (!due.length) { go("downloads"); return; }
    waitId = toast(finding);
    // a toast times out by itself: it stays until every file is found
    hold = window.setInterval(() => { if (!retoast(waitId, finding)) waitId = toast(finding); }, 4000);
    await getUpdates(game, due);
  } catch (e) { toast(errorText(e), true); }
  finally { window.clearInterval(hold); if (waitId) dismissToast(waitId); }
}

/** "Make sub-mod of" opens the picker (SubmodPicker.tsx, with search, pictures and gachamod's suggestions); a sub-mod
 *  gets "Unlink" instead, and the picker from its drawer line to move it to another mod. */
function subModItem(game: GameId, mod: ModEntry): MenuEntry {
  const all = lastMods.get(game) ?? [];
  if (mod.parent) {
    const p = all.find((m) => m.id === mod.parent);
    return { label: p ? t("Unlink from {mod}", { mod: p.name }) : t("Unlink from the mod"), icon: "link",
      title: t("Make it a separate mod again"), onClick: () => void setParent(game, mod, "", all) };
  }
  if (all.some((m) => m.parent === mod.id)) return { label: t("Make sub-mod of"), icon: "link", disabled: true, title: t("This mod already has sub-mods") };
  return { label: t("Make sub-mod of"), icon: "link",
    title: t("For an add-on to another mod, like a hair recolour for one outfit. Turns on and off with that mod"),
    onClick: () => askLib({ kind: "parent", game, mod }) };
}

/** "Outfit": which official outfit the mods are for, when they share a character that has some. The pick wins over
 *  what gachamod found; "Find it again" forgets it. */
function outfitItem(game: GameId, list: ModEntry[]): MenuEntry {
  const ch = list[0]?.character;
  if (!ch || list.some((m) => m.character?.toLowerCase() !== ch.toLowerCase())) return false;
  const outfits = outfitsOf(game, ch);
  if (!outfits.length) return false;
  const now = (m: ModEntry) => modOutfit(m)?.id ?? USUAL_LOOK;
  const one = list.every((m) => now(m) === now(list[0]!)) ? now(list[0]!) : null;
  return {
    label: t("Outfit"), icon: "shirt",
    title: t("The in-game outfit the mod replaces. A mod for one of {name}'s other outfits only shows while {name} wears it", { name: ch }),
    items: [
      { label: t("Usual outfit"), checked: one === USUAL_LOOK, title: t("The outfit every player has"), onClick: () => void setOutfit(game, list, USUAL_LOOK) },
      ...outfits.map((o) => ({ label: o.name, checked: one === o.id, onClick: () => void setOutfit(game, list, o.id) })),
      list.some((m) => m.outfitSet) && "-",
      list.some((m) => m.outfitSet) && { label: t("Find it again"), icon: "refresh", title: t("Forget your pick and let gachamod tell from the mod's files and name"), onClick: () => void setOutfit(game, list, "") },
    ],
  };
}

/** The character's tab for the mod's outfit, unless that tab is the one showing. */
function outfitModsItem(game: GameId, mod: ModEntry): MenuEntry {
  const o = modOutfit(mod);
  if (!o || !mod.character) return false;
  if (onCharacterPage(mod.character) && currentRoute().outfit === o.id) return false;
  return { label: t("View {outfit} mods", { outfit: o.name }), icon: "shirt", title: t("{name}'s mods that only show while {name} wears {outfit}", { name: mod.character, outfit: o.name }),
    onClick: () => showOutfitMods(game, mod.character!, o.id) };
}

export function profileItems(game: GameId, list: ModEntry[]): MenuEntry[] {
  const c = cachedProfiles(game);
  if (!c) return [{ label: t("Loading profiles"), disabled: true }];
  return c.list.map((p) => {
    const inIt = (m: ModEntry) => (p.active ? m.enabled : c.members.get(p.id)?.has(m.id) ?? false);
    const all = list.every(inIt);
    const one = list.length === 1, profile = p.name;
    const title = all ? (one ? t("Take it out of {profile}", { profile }) : t("Take them out of {profile}", { profile }))
      : p.active ? (one ? t("Add it to {profile}, the profile in use, so this turns the mod on", { profile }) : t("Add them to {profile}, the profile in use, so this turns them on", { profile }))
      : one ? t("Add it to {profile}", { profile }) : t("Add them to {profile}", { profile });
    return {
      label: p.name, checked: all, title,
      onClick: () => void setInProfile(game, p, list, !all).then(() => warmProfiles(game, true)),
    };
  });
}

registerMenu("mod", ({ game, mod, selection }) => {
  const list = selection && selection.length > 1 && selection.some((m) => m.id === mod.id) ? selection : [mod];
  const many = list.length > 1;
  const allOn = list.every((m) => m.enabled);
  const allFav = list.every((m) => m.favorite);
  const allKept = list.every((m) => m.noAutoFix);
  const broken = list.filter((m) => isBroken(healthOf(game, m.id)));
  const fromGb = list.filter((m) => m.source);
  const queued = queuedNow(game);
  const due = fromGb.filter((m) => updateDue(m, queued));
  const fetching = fromGb.filter((m) => m.updateAvailable && queued.has(m.source!.modId)).length;
  const reasons = [...new Set(broken.flatMap((m) => healthOf(game, m.id)?.reasons ?? []))];
  // a possible fix (fixes.ts reviewed: false) says so, so the player knows nobody has checked it on a mod like theirs
  const possibleFix = broken.length > 0 && broken.every((m) => healthOf(game, m.id)?.reviewed === false);
  const failing = broken.length === 1 ? [healthOf(game, broken[0]!.id)?.votes].find((v) => v?.fails) : undefined;
  const fixWhy = stops(reasons.slice(0, 3)) || t("A game update broke it. Updates the mod for the new version, or runs the fixer it needs");
  // problems the user can set aside, and mods whose problems were set aside already (lib/holds)
  const holds = holdsNow(game);
  const heldList = list.filter((m) => holdOn(holds, m));
  const hurt = (m: ModEntry) => ["broken", "unfixable"].includes(healthOf(game, m.id)?.status ?? "");
  const loud = list.filter((m) => holdOn(holds, m)?.kind !== "ignore" && (m.conflicts > 0 || (m.iniCount === 0 && !m.goes) || hurt(m)));
  const canWait = list.filter((m) => !holdOn(holds, m) && hurt(m));
  // turning on next to the character's other mods that are on (live skins switch instead, one at a time)
  const going = list.filter((m) => !m.enabled && !liveCharacterOf(game, m.id));
  const beside = !allOn && going.length ? overlappingAll(going, lastMods.get(game) ?? []).filter((o) => !liveCharacterOf(game, o.id)) : [];
  const shownInstead = liveShownInstead(game, mod.id);
  const ownFixer = gameFixer(game);
  return [
    many && { header: tn(list.length, "{n} mod selected", "{n} mods selected") },
    { label: allOn ? t("Turn off") : t("Turn on"), icon: "power", keys: "Space", onClick: () => void setOn(game, list, !allOn) },
    !many && !mod.enabled && !!shownInstead && { label: t("Show next to {mod}", { mod: shownInstead }), icon: "layers", keys: "Shift+Space",
      title: t("Turns it on next to {mod} instead of replacing it. The game shows it after it reloads mods once", { mod: shownInstead }),
      onClick: () => void setOn(game, list, true, lastMods.get(game), undefined, true) },
    beside.length > 0 && { label: t("Turn on with others"), icon: "layers", keys: "Shift+Space",
      title: beside.length === 1
        ? (many ? t("Turns them on and keeps {mod} on too, for mods that go together like a hair recolour and an outfit. Shift+click on a switch does the same", { mod: beside[0]!.name })
          : t("Turns it on and keeps {mod} on too, for mods that go together like a hair recolour and an outfit. Shift+click on a switch does the same", { mod: beside[0]!.name }))
        : (many ? t("Turns them on and keeps the {n} other mods on too, for mods that go together like a hair recolour and an outfit. Shift+click on a switch does the same", { n: beside.length })
          : t("Turns it on and keeps the {n} other mods on too, for mods that go together like a hair recolour and an outfit. Shift+click on a switch does the same", { n: beside.length })),
      onClick: () => void setOn(game, list, true, lastMods.get(game), undefined, true) },
    // its details are open already: its GameBanana page in Browse, or closing them for a mod from elsewhere
    !many && (currentRoute().modId !== mod.id ? { label: t("Details"), icon: "info", keys: "Enter", onClick: () => openDetails(mod) }
      : mod.source ? { label: t("View in Browse"), icon: "browse", title: t("The mod's GameBanana page in Browse"), onClick: () => go({ view: "browse", modId: mod.source!.modId }) }
      : { label: t("Close details"), icon: "x", onClick: () => closeRoute(["modId"]) }),
    !many && { label: t("Open folder"), icon: "folder", title: t("Open the folder in File Explorer"), onClick: () => openFolder(mod) },
    // away from its list (a profile, Updates, another character): its card in Mods
    !many && !listsMod(currentRoute(), mod) && { label: t("Show in Mods"), icon: "mods", title: t("Opens the mod's list in Mods, with the mod picked"),
      onClick: () => showInMods(game, mod) },
    // mods being fixed already are left to that run
    broken.length > 0 && (broken.some((m) => !fixingNow(m.id))
      ? { label: broken.every((m) => onlyWrong(healthOf(game, m.id))) ? t("Take back the wrong fix") : possibleFix ? t("Try a fix for the game update") : t("Fix for the game update"), icon: "wand", title: possibleFix ? stops([fixWhy, failing ? t("{text}. Undo puts the files back", { text: votesLine(failing)! }) : t("Nobody has checked this fix on a mod like this one yet. Undo puts the files back")]) : fixWhy, onClick: () => void fixForUpdate(game, broken.filter((m) => !fixingNow(m.id))) }
      : { label: t("Fixing for the game update"), icon: "wand", disabled: true }),
    due.length > 0 && { label: due.length === 1 ? t("Update") : t("Update ({n})", { n: due.length }), icon: "update",
      title: many && due.length === 1 ? t("Only {mod} has one", { mod: due[0]!.name }) : undefined, onClick: () => void getUpdates(game, due) },
    !many && mod.hasKeys && { label: t("Toggles"), icon: "key", title: t("Change the mod's toggle keys or turn them off"), onClick: () => openDetails(mod, "keys") },
    "-",
    !many && { label: t("Rename"), icon: "edit", keys: "F2", onClick: () => startRename(game, mod) },
    !many && subModItem(game, mod),
    many && { label: t("Copy share code"), icon: "link", title: t("A line of text with links and your settings, to paste in a chat"), onClick: () => void copyShareCode({ game, scope: "mods", modIds: list.map((m) => m.id) }) },
    many && { label: t("Share as .gmod"), icon: "share", title: t("A small file with GameBanana links and your settings, to send to a friend or another PC"), onClick: () => exportMods(game, list) },
    ...modMenuItems(game, list),
    "-",
    ...rare(
      !many && (mod.parts ?? 0) > 0 && { label: t("Parts"), icon: "layers", title: t("Folders inside the mod that turn on and off separately"), onClick: () => openDetails(mod, "parts") },
      !many && mod.conflicts > 0 && { label: t("Conflicts"), icon: "conflict", title: t("Mods that change the same parts as this one, to pick which one wins"), onClick: () => openDetails(mod, "conflicts") },
      !many && outfitModsItem(game, mod),
      !many && mod.iniCount > 0 && !loadsItself(game) && { label: t("View in 3D"), icon: "model", title: t("Shows the model with the toggles as they are now"), onClick: () => openDetails(mod, "model") },
      !many && !!ownFixer && !broken.length && mod.iniCount > 0 && { label: t("Run {tool}", { tool: fixerName(ownFixer.name) }), icon: "wand", disabled: fixingNow(mod.id),
        title: t("For a mod that looks broken though gachamod found nothing. Asks before the fixer runs for the first time. A backup is kept and Undo puts it back"),
        onClick: () => void runGameFixer(game, mod, ownFixer) },
      canWait.length > 0 && { label: t("Wait for an update"), icon: "bell-off",
        title: t("Hide the game update warning until you install a newer version"),
        onClick: () => void holdMods(game, canWait, "update") },
      loud.length > 0 && { label: t("Ignore problems"), icon: "hide",
        title: many ? t("Hide every warning about these mods, conflicts included") : t("Hide every warning about this mod, conflicts included"),
        onClick: () => void holdMods(game, loud, "ignore") },
      // muted and turned off together: unmuting turns it back on too (tools/deadEnds.ts)
      heldList.length > 0 && (!many && holds[mod.id]?.off && !mod.enabled
        ? { label: t("Turn on and unmute"), icon: "eye", title: t("Turn this mod back on and warn about it again"), onClick: () => void unmute(game, { modId: mod.id, name: mod.name }) }
        : { label: t("Show problems again"), icon: "eye",
          title: heldList.every((m) => holds[m.id]?.kind === "update") ? t("Stop waiting for an update and warn about it again now") : t("Warn about the problems again"),
          onClick: () => void releaseMods(game, heldList) }),
      list.some((m) => m.hasKeys) && { label: t("Toggles only while on screen"), icon: "keyboard", title: t("The mod's toggles only work while the character is on screen, so they stop taking keys meant for other mods"), onClick: () => void keysOnlyOnScreen(game, list.filter((m) => m.hasKeys)) },
      "-",
      { label: t("Profiles"), icon: "profiles", items: profileItems(game, list) },
      !many && copyModName(mod.name),
      !many && mod.source && { label: t("Open mod page"), icon: "browse", onClick: () => openModPage(mod) },
      !many && mod.source && { label: t("Open on GameBanana"), icon: "external", onClick: () => openOnGb(mod) },
      !many && !mod.source && { label: t("Find on GameBanana"), icon: "search", title: t("Looks for the mod's page by name and picture. Link it, and you hear of updates"), onClick: () => findOnline({ modId: mod.id, name: mod.name }) },
      !many && mod.source && { label: t("Remove the GameBanana link"), icon: "x", title: t("For a mod linked to the wrong page. The mod gets no updates from there any more"), onClick: () => void unlinkPage(game, mod) },
      fetching > 0 && { label: t("Show in Downloads"), icon: "downloads", title: tn(fetching, "Getting {n} new version", "Getting {n} new versions"), onClick: () => go("downloads") },
      fromGb.length > 0 && { label: t("Check for updates"), icon: "update", onClick: () => void checkForUpdates(game, fromGb) },
      many && { label: t("Combine into one mod"), icon: "layers", title: t("One mod with each of these as a part you can turn on or off in the mod's details. For mods that came in the same download"), onClick: () => void combineMods(game, list) },
      !many && { label: t("Copy share code"), icon: "link", title: t("A line of text with links and your settings, to paste in a chat"), onClick: () => void copyShareCode({ game, scope: "mods", modIds: [mod.id] }) },
      !many && { label: t("Share as .gmod"), icon: "share", title: t("A small file with GameBanana links and your settings, to send to a friend or another PC"), onClick: () => exportMods(game, list) },
      !many && !mod.preview && mod.source && { label: t("Get preview from GameBanana"), icon: "image", onClick: () => void previewFromGb(game, mod) },
      !many && mod.customPreview && { label: t("Reset preview"), icon: "undo", title: t("Go back to the picture the mod came with"), onClick: () => void resetPreview(game, mod) },
      "-",
      // set by gachamod by itself, or rarely changed
      { label: t("Favourite"), icon: "star", checked: allFav, onClick: () => void setFavourite(game, list, !allFav) },
      { label: t("Tags"), icon: "tag", onClick: () => askLib({ kind: "tags", game, mods: list }) },
      list.every((m) => !m.library) && { label: t("Set character"), icon: "characters", title: t("gachamod finds it by itself. Change it only when it guessed wrong"), onClick: () => askLib({ kind: "character", game, mods: list }) },
      outfitItem(game, list),
      !loadsItself(game) && list.some((m) => !m.goes) && { label: t("Exclude from automatic fixes"), icon: "lock", checked: allKept, title: noAutoFixTip(many), onClick: () => void setNoAutoFix(game, list, !allKept) },
    ),
    "-",
    { ...removeWords(list), icon: "trash", danger: true, keys: "Del", onClick: () => void trashMods(game, list) },
  ];
});

// whether "<game>.oneSkin" keeps mods of one character on together ("0"), read when a character menu opens
const togetherOk = new Map<GameId, boolean>();
const readTogether = (game: GameId) => void settings.get(`${game}.oneSkin`).then((v) => togetherOk.set(game, v === "0"), () => {});

/** A character's menu. `roster`: opened on its roster tile, which marking it as not owned can drop from view (the
 *  roster shows only owned ones), so that says so with Undo. */
export function characterMenu(game: GameId, name: string, roster = false): MenuEntry[] {
  const same = (m: ModEntry) => m.character?.toLowerCase() === name.toLowerCase();
  const mods = (lastMods.get(game) ?? []).filter(same);
  const known = lastMods.has(game);
  const hidden = isCharHidden(game, name);
  readTogether(game);
  const forAll = async (on: boolean) => {
    const all = await library.list(game);
    await setOn(game, all.filter(same), on, all);
  };
  // wear one outfit: it goes on, the character's other outfits go off (sub-mods follow their parent)
  const wear = async (id: string) => {
    try {
      const all = await library.list(game);
      const mod = all.find((m) => m.id === id);
      if (!mod) return;
      const offs = all.filter((m) => same(m) && !m.parent && m.enabled && m.id !== id).map((m) => m.id);
      // the mod's switch shows it's on: the toast counts what else changed (the other outfits and their sub-mods)
      await changeStates(game, t("{name} wears {mod}", { name, mod: mod.name }), mod.enabled ? [] : [id], offs, all, null, [id]);
    } catch (e) { toast(errorText(e), true); }
  };
  const outfits = mods.filter((m) => !m.parent).sort((a, b) => Number(b.enabled) - Number(a.enabled) || a.name.localeCompare(b.name));
  // on the character's page already: no Open page, and from the Online tab, their mods in Browse
  const here = onCharacterPage(name);
  return [
    { header: name },
    !here && { label: t("Open page"), icon: "characters", onClick: () => go({ view: "library", character: name }) },
    here && currentRoute().tab === "online"
      ? { label: t("View in Browse"), icon: "browse", title: t("Opens Browse with only {name}'s mods", { name }), onClick: () => go({ view: "browse", character: name }) }
      : { label: t("Find mods online"), icon: "browse", onClick: () => go({ view: "library", character: name, tab: "online" }) },
    { label: t("Open folder"), icon: "folder", disabled: known && !mods.length, title: known && !mods.length ? t("No mods for {name} yet", { name }) : t("Opens {name}'s mods in File Explorer", { name }),
      onClick: () => openCharacterFolder(lastMods.get(game) ?? [], name) },
    "-",
    { label: t("Wear"), icon: "layers", disabled: known && !outfits.length, title: known && !outfits.length ? t("No mods for {name} yet", { name }) : t("Pick the mod {name} wears. The others turn off", { name }),
      items: outfits.slice(0, 40).map((m) => ({ label: m.name, checked: m.enabled, onClick: () => void wear(m.id) })) },
    togetherOk.get(game) && { label: t("Turn on all mods"), icon: "power", disabled: known && (!mods.length || mods.every((m) => m.enabled)), onClick: () => void forAll(true) },
    { label: t("Turn all off"), icon: "power", disabled: known && !mods.some((m) => m.enabled), title: t("Turns off every mod for {name}", { name }), onClick: () => void forAll(false) },
    "-",
    { label: t("Owned"), keys: "O", checked: isOwned(game, name), title: t("Owned ones show under Owned in Mods"), onClick: () => void toggleOwned(game, name, roster && !!rosterViewPref.get().owned && isOwned(game, name)) },
    ...characterMenuItems(game, name, mods),
    ...rare(
      { label: t("Set a picture"), icon: "image", title: t("A file, a link, or one of {name}'s mod previews", { name }), onClick: () => askLib({ kind: "portrait", game, name }) },
      hidden
        ? { label: t("Show in the roster"), icon: "eye", onClick: () => setCharHidden(game, name, false) }
        : { label: t("Hide from the roster"), icon: "hide", onClick: () => setCharHidden(game, name, true) },
    ),
  ];
}
registerMenu("character", ({ game, name }) => characterMenu(game, name));

// ── global search ──

// The search asks on every key, so the mod list and the roster are kept, and loaded again after the library
// changes. The last list answers while the new one loads, since a scan can hold the library for seconds.
const KEEP = 60_000;
const keptLists: Array<{ stale(): void }> = [];
let watching = false;
function watchLibrary() {
  if (watching) return;
  watching = true;
  const stale = () => keptLists.forEach((k) => k.stale());
  held(library.onChanged(stale));
  onApp((e) => { if (e.type === "library-refresh") stale(); });
  onPublish(stale);
}
function kept<T>(load: (game: GameId) => Promise<T>) {
  let game: GameId | null = null, value: T | undefined, at = 0, loading: Promise<T> | null = null;
  const refresh = (g: GameId) => {
    const p = load(g);
    loading = p;
    p.then((v) => { if (loading === p) { value = v; at = Date.now(); loading = null; } }, () => { if (loading === p) loading = null; });
    return p;
  };
  const k = {
    get(g: GameId): Promise<T> {
      watchLibrary();
      if (g !== game) { game = g; value = undefined; at = 0; loading = null; }
      if (value === undefined) return loading ?? refresh(g);
      if (Date.now() - at > KEEP && !loading) refresh(g).catch(() => {});
      return Promise.resolve(value);
    },
    stale() { at = 0; loading = null; },
  };
  keptLists.push(k);
  return k;
}
const keptMods = kept((g) => library.list(g));
const keptRoster = kept(characterNames);
const modsFor = (game: GameId) => keptMods.get(game).catch(() => [] as ModEntry[]);

registerCommands("library.characters", async (query) => {
  const g = currentGame();
  if (!g) return [];
  // the search just opened: load them now so the first letters typed find them
  if (!query.trim()) { keptRoster.get(g.id).catch(() => {}); void modsFor(g.id); return []; }
  const one = charNoun(g.id, true), many = charNoun(g.id);
  const [names, mods] = await Promise.all([keptRoster.get(g.id).catch(() => []), modsFor(g.id)]);
  const count = new Map<string, number>();
  for (const m of mods) if (m.character) count.set(m.character.toLowerCase(), (count.get(m.character.toLowerCase()) ?? 0) + 1);
  const out: Command[] = [];
  for (const c of names) {
    const n = count.get(c.name.toLowerCase()) ?? 0;
    const img = portraitNow(g.id, c.name, c.icon);
    // the character page goes before "<name> mods online" even with no mods
    out.push({ id: `char:${g.id}:${c.name}`, title: c.name, section: "Characters", img, icon: "characters",
      keywords: `${one} ${many} character page installed mods skins outfits my`, hint: n ? tn(n, "{n} mod", "{n} mods") : undefined, priority: n ? 4 : 1,
      run: () => go({ view: "library", character: c.name }), menu: () => menuFor("character", { game: g.id, name: c.name }) });
  }
  return out;
});

// under "Check mods for updates" for "update", so Enter there never starts downloads by surprise
registerCommands("library.updates", async (query) => {
  const g = currentGame();
  if (!g || !query.trim()) return [];
  const queued = queuedNow(g.id);
  const n = (await modsFor(g.id)).filter((m) => updateDue(m, queued)).length;
  return n ? [{ id: "act:updateall", title: t("Update all ({n})", { n }), section: "Actions", icon: "downloads", keywords: "update all every mod mods upgrade newest version download",
    where: `${t("Mods")} › ${t("Updates")}`, priority: -50, run: () => void updateAll(g.id) }] : [];
});

registerCommands("library.mods", async (query) => {
  const g = currentGame();
  if (!g || !query.trim()) return [];
  const one = charNoun(g.id, true);
  const mods = await modsFor(g.id);
  // the best 60 matches, not the first 60 in folder order
  return mods
    .map((m): Command => ({
      id: `mod:${g.id}:${m.id}`, title: m.name, section: "Mods", icon: "mods",
      keywords: `${m.character ?? ""} ${one} installed mod ${m.tags.join(" ")} ${m.source?.submitter ?? ""}`,
      hint: m.enabled ? t("On") : t("Off"), where: `${t("Mods")} › ${m.character ?? t("No character")}`, run: () => go({ view: "library", modId: m.id }),
      menu: () => menuFor("mod", { game: g.id, mod: m }),
    }))
    .map((c) => ({ c, s: scoreCommand(query, c) }))
    .filter((x) => x.s > 0)
    .sort((a, b) => b.s - a.s)
    .slice(0, 60)
    .map((x) => x.c);
});
