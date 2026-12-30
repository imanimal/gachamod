// What can be done to installed mods, for every place that shows them (the grid, the bulk bar, the right-click menu,
// the details drawer): each change goes to the backend, reaches every screen through publish(), and records an Undo
// step. Owner: LIBRARY area.
import { characterFolder } from "./folders";
import { errorText, library, modKeys, profiles, shell, type Backup, type GameId, type ModChange, type ModEntry, type Profile, type ToolLink } from "../../lib/api";
import { keysChanged, recordBackups, recordEdit } from "../../ui/KeyEditor";
import type { MetaPatch } from "../../lib/api/library";
import { gbToolId, isAbort, modPage, queueLatest, updatable } from "../../lib/gamebanana";
import { fixMods } from "../../lib/fixes";
import { record } from "../../lib/history";
import { fineModsPref } from "../../lib/prefs";
import { currentGame, currentRoute, emitApp, go, goIn, patchRoute, replaceRoute } from "../../lib/store";
import { onCharacterPage } from "../../lib/here";
import { USUAL_LOOK, outfitFromName } from "../../lib/outfits";
import { layoutPick } from "../../lib/theme";
import { useSyncExternalStore } from "react";
import { retoast, toast } from "../../ui/toast";
import { showDownloads } from "../../lib/toastGo";
import { profilesChanged } from "../profiles/data";
import { changeStates, checkingUpdates, findUpdates, partlyChecked, publish, putStates, removeMods, stillHere, toggleMods, undoToast, updateCheck } from "./data";
import { livePlaceOf } from "../ingame/data";
import { previewChanged } from "./Preview";
import { askOverlap } from "./overlap";
import { notesText, oxford } from "../../lib/notes";
import { english, stops, t, tn } from "../../lib/i18n";
import type { IconName } from "../../ui/Icon";
import { asksMod, openVariantPicker, queuedNow, type QueueStep } from "../browse/cardQueue";

/** "Ellen hoodie" or "3 mods". */
export const modsName = (list: ModEntry[]) => (list.length === 1 ? list[0]!.name : tn(list.length, "{n} mod", "{n} mods"));

const fail = (e: unknown) => toast(errorText(e), true);

/** A failed turn on or off. When the message sends people to the mod's folder ("Open the folder to check it"), the
 *  toast opens it: the mod whose name the message has, or the only one asked about. */
export function failToggle(e: unknown, list: ModEntry[]) {
  const text = errorText(e);
  const mod = /Open the folder to check it|Check the mod's folder/i.test(english(text))
    ? list.find((m) => text.includes(m.name)) ?? (list.length === 1 ? list[0] : undefined)
    : undefined;
  if (mod) toast(text, true, { label: t("Show folder"), run: () => { shell.openPath(mod.path).catch(fail); } });
  else toast(text, true);
}

// ── on and off ──

/** Turn mods on or off with Undo. `prior` is every mod of the game as it was (fetched when not given), so mods the
 *  one-skin rule turns off come back on Undo too, and their cards offer Keep both (keepBothOffer). `keep` (Shift, or
 *  "Turn on with others") keeps the character's other mods on. `at` is unused (nothing asks any more). False when
 *  nothing changed. */
export async function setOn(game: GameId, list: ModEntry[], on: boolean, prior?: ModEntry[], _at?: Element | null, keep = false): Promise<boolean> {
  const ids = list.filter((m) => m.enabled !== on).map((m) => m.id);
  if (!ids.length) { toast(on ? t("They're already on") : t("They're already off")); return false; }
  clearKeepBoth();
  try {
    const all = prior ?? await library.list(game);
    let turnOffOthers: boolean | undefined;
    if (on && keep) turnOffOthers = false;
    else if (on) {
      const going = ids.map((id) => all.find((m) => m.id === id) ?? list.find((m) => m.id === id)!);
      turnOffOthers = (await askOverlap(game, going, all))?.turnOffOthers;
    }
    const change = await toggleMods(game, ids, on, all, turnOffOthers, ids.length > 1);
    noteSwap(game, ids, on, all, change, turnOffOthers);
    return true;
  } catch (e) { failToggle(e, list); return false; }
}

// ── Keep both: the card of a mod a swap turned off offers to turn it back on beside the other ──

/** How long a card offers Keep both after the swap that turned its mod off. */
const KEEP_BOTH_MS = 8000;
let keepOffers: { game: GameId; ids: Set<string> } | null = null;
let keepTimer = 0;
const keepSubs = new Set<() => void>();
function setKeepOffers(next: typeof keepOffers) {
  window.clearTimeout(keepTimer);
  keepOffers = next;
  if (next) keepTimer = window.setTimeout(() => setKeepOffers(null), KEEP_BOTH_MS);
  keepSubs.forEach((f) => f());
}

/** The next switch takes every Keep both offer away. */
export function clearKeepBoth() { if (keepOffers) setKeepOffers(null); }

/** After mods were turned on: the ones the one-skin rule turned off besides (a swap) offer Keep both on their cards. */
export function noteSwap(game: GameId, ids: string[], on: boolean, prior: ModEntry[], change: ModChange, turnOffOthers?: boolean) {
  if (!on || turnOffOthers === false) return;
  const asked = new Set(ids);
  const was = new Map(prior.map((m) => [m.id, m.enabled]));
  const off = change.changed.filter((m) => !asked.has(m.id) && was.get(m.id) && !m.enabled).map((m) => m.id);
  setKeepOffers(off.length ? { game, ids: new Set(off) } : null);
}

/** True while this mod's card offers Keep both. */
export function useKeepBoth(game: GameId, id: string): boolean {
  return useSyncExternalStore((f) => { keepSubs.add(f); return () => { keepSubs.delete(f); }; },
    () => !!keepOffers && keepOffers.game === game && keepOffers.ids.has(id));
}

/** The card's Keep both: the mod goes back on next to the ones that turned it off (turnOffOthers false). */
export async function keepBoth(game: GameId, mod: ModEntry) {
  clearKeepBoth();
  try {
    const all = await library.list(game);
    await toggleMods(game, [mod.id], true, all, false);
  } catch (e) { failToggle(e, [mod]); }
}

// ── sub-mods ──

/** Make a mod a sub-mod of another (an id), or a mod of its own again with "". With Undo. */
export async function setParent(game: GameId, mod: ModEntry, parent: string, all?: ModEntry[]): Promise<boolean> {
  const before = mod.parent ?? "";
  if (before === parent) return true;
  const list = all ?? await library.list(game).catch(() => [] as ModEntry[]);
  const name = (id: string) => list.find((m) => m.id === id)?.name ?? t("the other mod");
  // a skin that becomes a sub-mod stops switching in game (library.rs update_meta), so Undo puts it back in its place
  const place = parent ? livePlaceOf(game, mod.id) : null;
  const was = place && { mods: [{ id: mod.id, name: mod.name, on: mod.enabled, standby: !!mod.standby, live: place }] };
  try {
    // the other one's Conflict tag goes or comes back too
    const run = async (p: string) => { publish(game, { changed: [await library.updateMeta(game, mod.id, { parent: p })], removed: [], notes: [] }); emitApp({ type: "library-refresh", game }); };
    await run(parent);
    record({
      label: parent ? t("Made {mod} a sub-mod of {parent}", { mod: mod.name, parent: name(parent) }) : t("{mod} is a separate mod again", { mod: mod.name }),
      brief: parent ? t("Made the mod a sub-mod") : t("Made the sub-mod a separate mod again"),
      undo: async () => { await run(before); if (was) await putStates(game, was); },
      redo: () => run(parent),
    });
    return true;
  } catch (e) { fail(e); return false; }
}

// ── details (name, character, tags, favourite, adult) ──

function oldValues(m: ModEntry, p: MetaPatch): MetaPatch {
  const o: MetaPatch = {};
  if (p.name !== undefined) o.name = m.name;
  if (p.character !== undefined) o.character = m.character ?? "";
  if (p.tags !== undefined) o.tags = m.tags;
  if (p.notes !== undefined) o.notes = m.notes ?? "";
  if (p.favorite !== undefined) o.favorite = m.favorite;
  if (p.nsfw !== undefined) o.nsfw = m.nsfw;
  if (p.noAutoFix !== undefined) o.noAutoFix = !!m.noAutoFix;
  if (p.version !== undefined) o.version = m.version ?? "";
  // the user's pick, or "" when gachamod found it
  if (p.outfit !== undefined) o.outfit = m.outfitSet ? m.outfit ?? USUAL_LOOK : "";
  return o;
}

/** Change details of some mods as one step with Undo. `patchOf` gives each mod's change, or null to leave it. The
 *  field that changed shows it, so there's no toast unless `brief` says what to toast (no names). `lead` goes in
 *  front of it in that toast only (data.ts undoToast). */
export async function patchMods(game: GameId, list: ModEntry[], patchOf: (m: ModEntry) => MetaPatch | null, label: string, brief?: string, lead?: string): Promise<boolean> {
  const after: Array<[string, MetaPatch]> = [];
  const before: Array<[string, MetaPatch]> = [];
  for (const m of list) {
    const p = patchOf(m);
    if (!p || !Object.keys(p).length) continue;
    after.push([m.id, p]);
    before.push([m.id, oldValues(m, p)]);
  }
  if (!after.length) return false;
  const changed: ModEntry[] = [];
  const apply = async (rows: Array<[string, MetaPatch]>) => {
    changed.length = 0;
    // one that can't change (a read-only folder) leaves the ones before it changed: the screens show those
    try { for (const [id, p] of rows) changed.push(await library.updateMeta(game, id, p)); }
    finally { if (changed.length) publish(game, { changed: [...changed], removed: [], notes: [] }); }
  };
  try {
    await apply(after);
    const e = record({ label, brief, undo: () => apply(before), redo: () => apply(after) }, !brief || !!lead);
    if (brief && lead) undoToast(e, lead, brief);
    return true;
  } catch (e) {
    // and Undo takes those back
    const n = changed.length;
    if (n) record({ label, undo: () => apply(before.slice(0, n)), redo: () => apply(after.slice(0, n)) }, true);
    fail(e);
    return false;
  }
}

export function renameMod(game: GameId, m: ModEntry, name: string) {
  const n = name.trim();
  if (!n || n === m.name) return Promise.resolve(false);
  return patchMods(game, [m], () => ({ name: n }), t("Renamed {old} to {name}", { old: m.name, name: n }));
}

/** `quiet` for a field that shows the new character; from a dialog the mod can move to another character's group, so
 *  that toasts. */
export function setCharacter(game: GameId, list: ModEntry[], name: string, quiet = false) {
  const n = name.trim();
  const same = (m: ModEntry) => (m.character ?? "").toLowerCase() === n.toLowerCase();
  const one = list.length === 1;
  const brief = n ? (one ? t("Changed the mod's character") : tn(list.length, "Changed the character of {n} mod", "Changed the character of {n} mods"))
    : (one ? t("Cleared the mod's character") : tn(list.length, "Cleared the character of {n} mod", "Cleared the character of {n} mods"));
  return patchMods(game, list, (m) => (same(m) ? null : { character: n }),
    n ? t("Set {mods} to {name}", { mods: modsName(list), name: n }) : t("Cleared the character of {mods}", { mods: modsName(list) }), quiet ? undefined : brief);
}

export function addTag(game: GameId, list: ModEntry[], tag: string) {
  const tg = tag.trim();
  if (!tg) return Promise.resolve(false);
  return patchMods(game, list, (m) => (m.tags.some((x) => x.toLowerCase() === tg.toLowerCase()) ? null : { tags: [...m.tags, tg] }),
    t("Tagged {mods} \"{tag}\"", { mods: modsName(list), tag: tg }));
}

/** The tag's chip goes away and getting it back takes typing, so this toasts with Undo. */
export function removeTag(game: GameId, list: ModEntry[], tag: string) {
  const low = tag.toLowerCase();
  const had = list.filter((m) => m.tags.some((x) => x.toLowerCase() === low)).length;
  return patchMods(game, list, (m) => (m.tags.some((x) => x.toLowerCase() === low) ? { tags: m.tags.filter((x) => x.toLowerCase() !== low) } : null),
    t("Removed the tag \"{tag}\" from {mods}", { tag, mods: modsName(list) }),
    list.length === 1 ? t("Removed the tag") : tn(had, "Removed the tag from {n} mod", "Removed the tag from {n} mods"));
}

/** For one mod the star or switch shows the new state, so this is quiet unless `say` gives the toast's words (a button
 *  that goes away when used). Several at once toast a count, since a second click doesn't put a mixed selection back. */
export function setFavourite(game: GameId, list: ModEntry[], on: boolean, say?: string) {
  const n = list.filter((m) => m.favorite !== on).length;
  say ??= list.length > 1
    ? (on ? tn(n, "Added {n} mod to favourites", "Added {n} mods to favourites") : tn(n, "Removed {n} mod from favourites", "Removed {n} mods from favourites"))
    : undefined;
  return patchMods(game, list, (m) => (m.favorite === on ? null : { favorite: on }),
    on ? t("Added {mods} to favourites", { mods: modsName(list) }) : t("Removed {mods} from favourites", { mods: modsName(list) }), say);
}

/** The official outfit some mods are for: an outfit id, USUAL_LOOK for the character's usual outfit, or "" to let
 *  gachamod find it again from the files and names. The tag and the menu's check show it, so there's no toast. */
export function setOutfit(game: GameId, list: ModEntry[], outfit: string) {
  const same = (m: ModEntry) => (outfit === "" ? !m.outfitSet : !!m.outfitSet && (m.outfit ?? USUAL_LOOK) === outfit);
  return patchMods(game, list, (m) => (same(m) ? null : { outfit }),
    outfit === "" ? t("Let gachamod find the outfit of {mods}", { mods: modsName(list) }) : t("Set the outfit of {mods}", { mods: modsName(list) }));
}

/** A character's page in Mods with only the mods for one official outfit (USUAL_LOOK: the usual one). */
export function showOutfitMods(game: GameId, character: string, outfit: string) {
  if (currentGame()?.id === game && onCharacterPage(character)) patchRoute({ outfit, tab: undefined, modId: undefined });
  else goIn(game, { view: "library", character, outfit });
}

/** Browse's menu entry for a GameBanana mod whose name says which outfit it is for (the card's Needs tag): your mods
 *  for that outfit. Null when the name is unclear. */
export function gbOutfitItem(game: GameId, character: string | null | undefined, name: string) {
  const o = outfitFromName(game, character, name);
  if (!o || !character) return null;
  return { label: t("View {outfit} mods", { outfit: o.name }), icon: "shirt" as const,
    title: t("Your mods for {name}'s {outfit} outfit", { name: character, outfit: o.name }), onClick: () => showOutfitMods(game, character, o.id) };
}

/** The hover tip of "Exclude from automatic fixes": the switch in a mod's details and the menu entry. */
export const noAutoFixTip = (many = false) => (many
  ? t("gachamod won't change these mods' files when it fixes many mods at once (Fix all, game update fixes, fixer tools). You can still fix one by hand")
  : t("gachamod won't change this mod's files when it fixes many mods at once (Fix all, game update fixes, fixer tools). You can still fix it by hand here"));

/** Leave mods out of fixes that run on many mods at once or by themselves. For one mod the switch shows it, so this is
 *  quiet; several at once toast a count, like favourites. */
export function setNoAutoFix(game: GameId, list: ModEntry[], on: boolean) {
  const n = list.filter((m) => !!m.noAutoFix !== on).length;
  const say = list.length > 1
    ? (on ? tn(n, "Excluded {n} mod from automatic fixes", "Excluded {n} mods from automatic fixes") : tn(n, "Included {n} mod in automatic fixes", "Included {n} mods in automatic fixes"))
    : undefined;
  return patchMods(game, list, (m) => (!!m.noAutoFix === on ? null : { noAutoFix: on }),
    on ? t("Excluded {mods} from automatic fixes", { mods: modsName(list) }) : t("Included {mods} in automatic fixes", { mods: modsName(list) }), say);
}

export async function setAdult(game: GameId, list: ModEntry[], on: boolean) {
  const ids = new Set(list.map((m) => m.id)), was = fineModsPref.get();
  const fine = [...was.filter((id) => !ids.has(id)), ...(on ? [] : ids)];
  const alone = !on && list.every((m) => !m.nsfw);
  // its Undo is the mark's below, unless there was no mark
  if (alone) return fineModsPref.set(fine, t("Marked {mods} as fine for everyone", { mods: modsName(list) }));
  await fineModsPref.set(fine);
  return patchMods(game, list, (m) => (m.nsfw === on ? null : { nsfw: on }),
    on ? t("Marked {mods} as for adults", { mods: modsName(list) }) : t("Marked {mods} as fine for everyone", { mods: modsName(list) }));
}

// ── trash, export, files and links ──

export async function trashMods(game: GameId, list: ModEntry[]) {
  if (!list.length) return;
  try { await removeMods(game, list); } catch (e) { fail(e); }
}

/** Make several mods the parts of one mod (each part switches on or off in its details). */
export async function combineMods(game: GameId, list: ModEntry[]) {
  if (list.length < 2) return;
  try {
    const c = await library.merge(game, list.map((m) => m.id));
    publish(game, c);
    // the backend's notes name the new mod and its parts: the toast doesn't
    const notes = c.notes.map((n) => (/^Combined \d+ mods into /.test(n) ? t("Combined {n} mods into one", { n: list.length })
      : / the same things as another part, so (it's|they're) off$/.test(n) ? t("Parts that draw the same things as another part are off") : n));
    toast(notesText(notes), false, c.changed[0] ? { label: t("View parts"), run: () => openDetails(c.changed[0]!, "parts") } : undefined);
  } catch (e) { fail(e); }
}

export function exportMods(game: GameId, list: ModEntry[]) {
  if (list.length) emitApp({ type: "export-mods", game, modIds: list.map((m) => m.id) });
}

export function openFolder(m: ModEntry) { shell.openPath(m.path).catch(fail); }
/** A character's own folder in Mods. `mods`: all of the game's. */
export function openCharacterFolder(mods: ModEntry[], name: string) {
  const at = characterFolder(mods, name);
  if (at) shell.openPath(at).catch(fail);
}
/** The mod's page, here in Browse. */
export function openModPage(m: ModEntry) {
  if (!m.source) return;
  const tool = gbToolId(m.source.url);
  go(tool === null ? { view: "browse", modId: m.source.modId } : { view: "browse", toolId: tool });
}
/** The same page on the website, for the menu's "Open on GameBanana". */
export function openOnGb(m: ModEntry) { if (m.source) shell.openUrl(m.source.url).catch(fail); }

/** Open a mod's details: in place on a page that shows mods, else in Mods. */
export function openDetails(m: Pick<ModEntry, "id">, section?: DrawerSection) {
  drawerSection = section ? { id: m.id, section } : null;
  const r = currentRoute();
  // with the details docked beside the mods (Three panes), picking another mod swaps it in place, so Back leaves the page
  // instead of stepping through every mod looked at
  if (r.modId && r.view !== "profiles" && layoutPick().format === "panes") replaceRoute({ ...r, modId: m.id });
  else if (r.view === "library" || (r.view === "profiles" && r.profile !== undefined)) go({ ...r, modId: m.id });
  else go({ view: "library", modId: m.id });
}
/** A part of the drawer to scroll to when it opens: its parts, toggles, conflicts, files and size, or its 3D view. It stays until
 *  the drawer has scrolled there (clearDrawerSection), so an effect that runs twice still finds it. */
export type DrawerSection = "keys" | "conflicts" | "files" | "model" | "ingame" | "parts";
let drawerSection: { id: string; section: DrawerSection } | null = null;
export const drawerSectionFor = (id: string): DrawerSection | null => (drawerSection?.id === id ? drawerSection.section : null);
export function clearDrawerSection() { drawerSection = null; }

// ── GameBanana ──

/** Fetch the first picture of a mod's GameBanana page as its preview. */
export async function previewFromGb(game: GameId, m: ModEntry) {
  if (!m.source) return;
  try {
    const page = await modPage(m.source.modId);
    const img = page?.images[0];
    const url = img ? img.s800 ?? img.full ?? img.s530 : null;
    if (!url) { toast(t("The mod has no pictures on GameBanana")); return; }
    // the new picture shows on the card and in the details
    const e = await library.fetchPreview(game, m.id, url);
    publish(game, { changed: [e], removed: [], notes: [] });
  } catch (e) { toast(t("Couldn't get a preview. {error}", { error: errorText(e) }), true); }
}

/** A mod's preview changed: every screen shows the new picture. */
export function previewSaved(game: GameId, e: ModEntry) { previewChanged(e.preview); publish(game, { changed: [e], removed: [], notes: [] }); }

/** The user's own preview picture, read before it's replaced or reset so Undo can put it back. It's kept as a Blob,
 *  which the webview can hold outside the script heap, and read back with putPreview. */
export async function ownPreview(game: GameId, m: ModEntry): Promise<{ blob: Blob; ext: string } | null> {
  if (!m.customPreview || !m.preview) return null;
  try {
    const bytes = await library.customPreview(game, m.id);
    const ext = m.preview.split(/[?#]/)[0]!.split(".").pop()?.toLowerCase() ?? "";
    return bytes.byteLength ? { blob: new Blob([bytes]), ext: ["png", "jpg", "jpeg", "webp", "gif"].includes(ext) ? ext : "png" } : null;
  } catch { return null; }
}

/** Set a mod's preview from a picture kept as a Blob (ownPreview, a paste or a 3D snapshot). */
export async function putPreview(game: GameId, id: string, blob: Blob, ext: string): Promise<ModEntry> {
  return library.setPreviewData(game, id, new Uint8Array(await blob.arrayBuffer()), ext);
}

/** Go back to the picture the mod came with (from its folder or GameBanana). Undo puts the user's own one back. The
 *  user's picture is deleted and the Reset preview button goes away, so it toasts with Undo. */
export async function resetPreview(game: GameId, m: ModEntry) {
  if (!m.customPreview) return;
  try {
    const own = await ownPreview(game, m);
    previewSaved(game, await library.clearPreview(game, m.id));
    if (!own) return;
    record({
      label: t("Reset the preview of {mod}", { mod: m.name }),
      brief: t("Reset the preview"),
      undo: async () => previewSaved(game, await putPreview(game, m.id, own.blob, own.ext)),
      redo: async () => previewSaved(game, await library.clearPreview(game, m.id)),
    });
  } catch (e) { toast(t("Couldn't reset the preview. {error}", { error: errorText(e) }), true); }
}

/** Check some mods for updates now, keeping the marks on the others. A toast says what it's waiting on, and the
 *  result replaces it. */
export async function checkForUpdates(game: GameId, list: ModEntry[]) {
  const withSource = list.filter(updatable);
  if (!withSource.length) { toast(t("Only mods from GameBanana can be checked")); return; }
  // one check per game at a time: asking while one runs waits for it, and that one says the result
  if (checkingUpdates(game)) toast(t("Checking for mod updates"));
  return updateCheck(game, async () => {
    const waitText = withSource.length === 1 ? t("Checking the mod on GameBanana") : tn(withSource.length, "Checking {n} mod on GameBanana", "Checking {n} mods on GameBanana");
    let waitId = toast(waitText);
    // keep the wait showing until the answer comes (a toast times out by itself)
    const hold = window.setInterval(() => { if (!retoast(waitId, waitText)) waitId = toast(waitText); }, 4000);
    const say = (text: string, action?: Parameters<typeof toast>[2], bad = false) => { if (!retoast(waitId, text, action, bad)) toast(text, bad, action); };
    try {
      const r = await findUpdates(game, withSource);
      if (r.failed >= r.tracked) {
        window.clearInterval(hold);
        say(t("Couldn't check for updates: {error}", { error: errorText(r.error) }), { label: t("Try again"), run: () => void checkForUpdates(game, list) }, true);
        return;
      }
      const found = new Set(r.ids);
      const all = await library.list(game);
      const asked = new Set(withSource.map((m) => m.id));
      const marks = all.filter((m) => (asked.has(m.id) ? found.has(m.id) : m.updateAvailable)).map((m) => m.id);
      await library.markUpdates(game, marks);
      emitApp({ type: "library-refresh", game });
      const hits = withSource.filter((m) => found.has(m.id));
      const part = partlyChecked(r);
      window.clearInterval(hold);
      if (!hits.length) say(part ?? (withSource.length === 1 ? t("The mod is up to date") : t("They're all up to date")));
      else say(stops([withSource.length === 1 ? t("The mod has an update") : tn(hits.length, "{n} mod has an update", "{n} mods have an update"), ...(part ? [part] : [])]),
        { label: t("Get it"), run: () => getUpdates(game, hits.map((m) => ({ ...m, updateAvailable: true }))) });
    } catch (e) {
      window.clearInterval(hold);
      if (!retoast(waitId, errorText(e), undefined, true)) fail(e);
    }
  });
}

// mods whose update is being looked up on GameBanana, so their Update badge shows it's busy
const updating = new Set<string>();
const updatingSubs = new Set<() => void>();
const setUpdating = (id: string, on: boolean) => {
  if (on) updating.add(id); else updating.delete(id);
  updatingSubs.forEach((f) => f());
};
/** True while getUpdate is finding this mod's newer file. */
export function useUpdating(id: string): boolean {
  return useSyncExternalStore((f) => { updatingSubs.add(f); return () => { updatingSubs.delete(f); }; }, () => updating.has(id));
}

/** A mod whose update is there to get: GameBanana has a newer file and the download queue isn't getting it already. */
export const updateDue = (m: ModEntry, queued: ReadonlyMap<number, unknown>) => m.updateAvailable && !!m.source && !queued.has(m.source.modId);

/** What stands in for a mod's Update (or Download again) button while the queue gets it: "Downloading" opens
 *  Downloads, "Pick parts" opens the picker when the file holds several mods. */
export function updateInQueue(q: QueueStep): { icon: IconName; label: string; title: string; run: () => void } {
  if (q.state === "needsChoice") {
    const mod = asksMod(q.id);
    return { icon: "layers", label: mod ? t("Pick the mod") : t("Pick parts"), title: mod ? t("This goes into one of your mods. Pick which one") : t("The file holds several mods. Click to pick which to install"), run: () => openVariantPicker(q.id) };
  }
  const [label, title] = q.state === "installing" ? [t("Installing"), t("Installing it now. Click to see it in Downloads")]
    : q.state === "waiting" ? [t("Queued"), t("Waiting for the downloads before it. Click to see it in Downloads")]
    : [t("Downloading"), t("Downloading it now. Click to see it in Downloads")];
  return { icon: "downloads", label, title, run: () => go("downloads") };
}

export async function getUpdate(game: GameId, m: ModEntry) {
  if (!m.source || updating.has(m.id) || queuedNow(game).has(m.source.modId)) return;
  setUpdating(m.id, true);
  try {
    const item = await queueLatest(game, m.source.modId, m.id);
    if (item) toast(t("Downloading the update"), false, showDownloads());
    else toast(t("Couldn't find a newer file for {mod} on GameBanana", { mod: m.name }), true);
  } catch (e) { if (!isAbort(e)) fail(e); }
  finally { setUpdating(m.id, false); }
}

/** Download the update of each of these mods that has one and isn't downloading yet, with one toast for all of them. */
export async function getUpdates(game: GameId, list: ModEntry[], onStep?: (done: number, total: number) => void) {
  const queued = queuedNow(game);
  const due = list.filter((m) => updateDue(m, queued));
  if (due.length === 1) return getUpdate(game, due[0]!);
  if (!due.length) return;
  // a mod whose page has no newer file is named; a download that couldn't start (offline, no Mods folder, a full
  // drive) is counted apart, with the first reason
  const missed: string[] = [];
  const failed: string[] = [];
  let firstError: unknown = null;
  for (const [n, m] of due.entries()) {
    onStep?.(n, due.length);
    try { if (!(await queueLatest(game, m.source!.modId, m.id))) missed.push(m.name); }
    catch (e) { if (!failed.length) firstError = e; failed.push(m.name); }
  }
  const got = due.length - missed.length - failed.length;
  const first = missed.slice(0, 3).join(", ");
  const names = missed.length > 3 ? t("{names}, and {n} more", { names: first, n: missed.length - 3 }) : first;
  const downloading = tn(got, "Downloading {n} update", "Downloading {n} updates");
  const found = !missed.length ? (got ? downloading : null)
    : got ? t("{text}. Couldn't find a newer file for {names}", { text: downloading, names })
    : t("Couldn't find a newer file for {names}", { names });
  const broke = failed.length ? t("Couldn't download {mods}: {error}", { mods: oxford(failed, 4), error: errorText(firstError) }) : null;
  toast(stops([found, broke].filter((x): x is string => !!x)), !got, got ? showDownloads() : undefined);
}

// ── fixes and keys ──

/** Swap the outdated hashes of these mods (lib/fixes.ts says what happened, with Undo). */
export async function fixForUpdate(game: GameId, list: ModEntry[]) {
  try { await fixMods(game, list.map((m) => m.id)); } catch (e) { fail(e); }
}

/** Run the game's own fixer on a mod the check found nothing wrong with. */
export async function runGameFixer(game: GameId, mod: ModEntry, tool: ToolLink) {
  try { await fixMods(game, [mod.id], true, undefined, tool); } catch (e) { fail(e); }
}

/** Make the toggles of these mods work only while their character is on screen. Each ini is written with a backup,
 *  and one Undo puts every one back. Mods that can't take the check stay as they were, and the toast names them. `cant`:
 *  the names of others that are known not to. */
export async function keysOnlyOnScreen(game: GameId, list: ModEntry[], cant: string[] = []) {
  if (!list.length) return;
  const said = t("Made the mod's toggles work only while on screen");
  if (list.length === 1 && !cant.length) {
    const id = list[0]!.id;
    try { recordEdit(game, id, await modKeys.onScreen(game, id, true), t("The toggles already work only while on screen"), said); } catch (e) { fail(e); }
    return;
  }
  const taken: Array<{ game: string; modId: string; backup: Backup }> = [];
  const stayed = [...cant];
  let failed: unknown = null;
  for (const m of list) {
    try {
      const r = await modKeys.onScreen(game, m.id, true);
      keysChanged(game, m.id);
      if (r.backup) taken.push({ game, modId: m.id, backup: r.backup }); else stayed.push(m.name);
    } catch (e) { failed ??= e; stayed.push(m.name); }
  }
  const left = stayed.length ? t("Couldn't do it in {mods}", { mods: oxford(stayed, 4) }) : "";
  if (!taken.length) {
    if (failed) fail(failed); else toast(left || t("The toggles already work only while on screen"));
    return;
  }
  const n = taken.length;
  const label = tn(n, "Toggles of {n} mod work only while on screen", "Toggles of {n} mods work only while on screen");
  recordBackups(label, taken, { brief: left ? stops([label, left]) : label });
}

// ── profiles ──

/** Put mods in a profile or take them out, with Undo. The profile in use is the mods that are on, so for it this
 *  turns them on or off; another profile only has its list changed, and no files move until you switch to it. */
export async function setInProfile(game: GameId, p: Profile, list: ModEntry[], on: boolean) {
  const label = on ? t("Added {mods} to {profile}", { mods: modsName(list), profile: p.name }) : t("Took {mods} out of {profile}", { mods: modsName(list), profile: p.name });
  const briefOf = (n: number) => on ? (n === 1 ? t("Added the mod to the profile") : tn(n, "Added {n} mod to the profile", "Added {n} mods to the profile"))
    : (n === 1 ? t("Took the mod out of the profile") : tn(n, "Took {n} mod out of the profile", "Took {n} mods out of the profile"));
  try {
    if (p.active) {
      // the profile in use is the mods that are on: one mod's switch shows it, several at once get a toast
      const ids = list.map((m) => m.id);
      await changeStates(game, label, on ? ids : [], on ? [] : ids, await library.list(game), ids.length > 1 ? briefOf(ids.length) : null);
      profilesChanged(game);
      return;
    }
    const members = new Set(await profiles.members(p.id));
    const moving = list.filter((m) => members.has(m.id) !== on);
    if (!moving.length) { toast(on ? t("Already in the profile") : t("Not in the profile")); return; }
    const put = async (want: boolean) => {
      const { change } = await profiles.setMods(p.id, (await stillHere(game, moving)).map((m) => m.id), want);
      // Undo can come once this profile is in use (its hotkey): the mods turn on or off then, and the screens show it
      if (change.changed.length) publish(game, change);
      profilesChanged(game);
    };
    await put(on);
    record({ label, brief: briefOf(moving.length), undo: () => put(!on), redo: () => put(on) });
  } catch (e) { fail(e); }
}

// ── profile lists for menus (menus are built at once, so they read what was loaded last) ──

const profileCache = new Map<GameId, { list: Profile[]; members: Map<number, Set<string>>; at: number }>();
const loading = new Set<GameId>();
export function warmProfiles(game: GameId, force = false) {
  const c = profileCache.get(game);
  if (loading.has(game) || (!force && c && Date.now() - c.at < 10_000)) return;
  loading.add(game);
  (async () => {
    const list = await profiles.list(game);
    const members = new Map<number, Set<string>>();
    for (const p of list) members.set(p.id, new Set(await profiles.members(p.id)));
    profileCache.set(game, { list, members, at: Date.now() });
  })().catch(() => {}).finally(() => loading.delete(game));
}
export function cachedProfiles(game: GameId) { warmProfiles(game); return profileCache.get(game) ?? null; }
