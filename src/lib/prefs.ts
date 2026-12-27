// Preferences every screen reads and any screen can change, kept live: change one anywhere and every screen showing
// it updates at once. Stored in the app's settings (lib/api settings) so they survive restarts and travel with a
// settings export. Changes the user makes through these setters can be undone (lib/history.ts). Owner: skeleton.
import { useSyncExternalStore } from "react";
import { joins } from "./activity";
import { settings } from "./api";
import { background } from "./clickWait";
import type { GbKind } from "./gamebanana";
import { record } from "./history";
import { t } from "./i18n";
import { go } from "./store";
import { place, settingPlace, type Place } from "./where";

export interface Pref<T> {
  get: () => T;
  use: () => T;
  /** Set and save. `label` records an undo step for Ctrl+Z and the title bar's undo list ("Blocked Somebody"), without
   *  a toast: the control that changed it shows the new state. `say` adds a toast with Undo, for a change that reaches
   *  past what's on screen: true shows the label, a string shows those words instead (no names in toasts). `brief`
   *  is the name-free words for Undo and Redo when the label names things and `say` isn't a string. `place` is where
   *  the setting lives (lib/where.ts): the Undo toast links to it, so people know where to change it back later. */
  set: (v: T, label?: string, say?: true | string, brief?: string, place?: Place) => Promise<void>;
  /** Resolves once the saved value has been read. */
  ready: Promise<void>;
}

const all = new Map<string, Pref<unknown>>();
const rereads = new Map<string, () => Promise<void>>();

// The menu over the game is a window of its own with its own copy of every preference. A change is said through the
// storage both share, which wakes the other window only, and that one reads the setting again.
const SAID = "gm.pref.said";
function tellOthers(key: string) { try { localStorage.setItem(SAID, `${key}\n${Date.now()}\n${Math.random()}`); } catch { /* storage off: the other window reads it at its next start */ } }
if (typeof window !== "undefined") window.addEventListener("storage", (e) => { if (e.key === SAID && e.newValue) void rereads.get(e.newValue.split("\n")[0]!)?.(); });

/** Read every preference in use again, after the saved settings changed underneath them (a settings import or its
 *  undo), so screens show the new values without a restart. */
export async function reloadPrefs(): Promise<void> { await Promise.all([...rereads.values()].map((f) => f())); }

/** A preference saved under `key`, parsed with `parse` (bad values fall back). */
export function pref<T>(key: string, fallback: T, parse: (raw: string) => T | undefined, write: (v: T) => string): Pref<T> {
  const hit = all.get(key);
  if (hit) return hit as Pref<T>;
  let value = fallback;
  let touched = false;
  // the text saved under the key as far as this pref knows, so setting what's saved already writes nothing
  let stored: string | null = null;
  const subs = new Set<() => void>();
  const emit = () => subs.forEach((f) => f());
  // read on first use, not at import time (the demo backend registers itself after the modules load)
  let loading: Promise<void> | null = null;
  // nobody who presses something waits for it, unless they ask for `ready`
  const load = () => loading ??= background(() => settings.get(key)).then((raw) => {
    if (raw === null || raw === undefined || touched) return;
    stored = raw;
    try { const v = parse(raw); if (v !== undefined) { value = v; emit(); } } catch { /* keep the fallback */ }
  }).catch(() => {});
  const sub = (f: () => void) => { void load(); subs.add(f); return () => { subs.delete(f); }; };
  // read again after the saved settings changed underneath (a settings import); one never read waits for its first use
  rereads.set(key, () => {
    if (!loading && !touched) return Promise.resolve();
    touched = false;
    return loading = settings.get(key).then((raw) => {
      if (touched) return;
      stored = raw ?? null;
      let v = fallback;
      if (raw !== null && raw !== undefined) { try { const x = parse(raw); if (x !== undefined) v = x; } catch { /* keep the fallback */ } }
      if (v !== value) { value = v; emit(); }
    }).catch(() => {});
  });
  const save = async (v: T) => {
    touched = true;
    value = v;
    emit();
    const raw = write(v);
    if (raw === stored) return;
    stored = raw;
    try { await settings.set(key, raw); tellOthers(key); } catch (e) { if (stored === raw) stored = null; throw e; }
  };
  const p: Pref<T> = {
    get: () => { void load(); return value; },
    use: () => useSyncExternalStore(sub, () => value),
    get ready() { return joins(load()); },
    set: async (v, label, say, brief, place) => {
      const before = value;
      await save(v);
      if (label) record({ label, brief: typeof say === "string" ? say : brief, place, undo: () => save(before), redo: () => save(v) }, !say);
    },
  };
  all.set(key, p as Pref<unknown>);
  return p;
}

export const jsonPref = <T>(key: string, fallback: T) => pref<T>(key, fallback, (r) => JSON.parse(r) as T, (v) => JSON.stringify(v));

// ── mods for adults ──

export type NsfwMode = "hide" | "blur" | "show";
const NSFW_LABEL: Record<NsfwMode, string> = { hide: t("Hidden"), blur: t("Blurred"), show: t("Shown") };
const NSFW_UNDO: Record<NsfwMode, string> = { hide: t("Mods for adults: hidden"), blur: t("Mods for adults: blurred"), show: t("Mods for adults: shown") };
/** The player's own mods they said anyone may see (library ids), whatever is known about them otherwise. */
export const fineModsPref = jsonPref<string[]>("ui.nsfw.fine", []);
export const nsfwPref = pref<NsfwMode>("ui.nsfw", "blur", (r) => (r === "hide" || r === "show" || r === "blur" ? r : undefined), (v) => v);
export const useNsfw = () => nsfwPref.use();
/** GameBanana's content ratings set apart from the main switch (lib/adult.ts has the ratings and what they do). */
export const ratingChoicesPref = jsonPref<Partial<Record<string, NsfwMode>>>("ui.nsfw.ratings", {});
/** The ratings for adults, which the main switch sets all at once (lib/adult.ts RATINGS). */
const ADULT_RATINGS = ["sa", "lp", "st", "sc", "pn", "nu", "ft", "rp"];
/** What Hide nudity hides: nudity, sexual acts, fetish content, and mods whose ratings aren't confirmed yet. The
 *  milder ratings (swimsuits, poses, innuendo) show. */
const NUDITY = ["pn", "nu", "sc", "ft", "rp"];

/** The main switch's quick choices: Hide all, Hide nudity, Blur, Show. "custom" when ratings are set one by one in
 *  Settings in a way none of them matches. */
export type AdultPreset = NsfwMode | "nudity";
const PRESET_UNDO: Record<AdultPreset, string> = { ...NSFW_UNDO, hide: t("Mods for adults: all hidden"), nudity: t("Mods for adults: nudity hidden") };

const otherChoices = (choices: Partial<Record<string, NsfwMode>>) => Object.fromEntries(Object.entries(choices).filter(([k]) => !ADULT_RATINGS.includes(k)));

/** Which quick choice the settings match. */
export function adultPresetOf(main = nsfwPref.get(), choices = ratingChoicesPref.get()): AdultPreset | "custom" {
  const adult = ADULT_RATINGS.map((k) => choices[k] ?? main);
  if (adult.every((v) => v === main)) return main;
  return ADULT_RATINGS.every((k, i) => adult[i] === (NUDITY.includes(k) ? "hide" : "show")) ? "nudity" : "custom";
}

/** Pick one of the quick choices, everywhere at once, as one step for Undo: every rating for adults follows it, and
 *  the ones set apart are dropped. `say` toasts it, for a menu or command that closes and leaves mods hidden or shown
 *  with nothing on screen that says why. */
export function setAdultPreset(p: AdultPreset, say = false) {
  const before = { main: nsfwPref.get(), choices: ratingChoicesPref.get() };
  const kept = otherChoices(before.choices);
  const after = p === "nudity"
    ? { main: "show" as NsfwMode, choices: { ...kept, ...Object.fromEntries(NUDITY.map((k) => [k, "hide" as NsfwMode])) } }
    : { main: p, choices: kept };
  if (after.main === before.main && JSON.stringify(after.choices) === JSON.stringify(before.choices)) return;
  const apply = async (s: typeof before) => { await ratingChoicesPref.set(s.choices); await nsfwPref.set(s.main); };
  void apply(after);
  record({ label: PRESET_UNDO[p], undo: () => apply(before), redo: () => apply(after) }, !say);
}

/** Hide, blur or show every mod for adults (setAdultPreset). */
export const setNsfw = (v: NsfwMode, say = false) => setAdultPreset(v, say);
export const nsfwLabel = (v: NsfwMode) => NSFW_LABEL[v];

// ── creators (GameBanana members): follow, favourite, prioritize, block ──

export interface CreatorRef { id: number; name: string; avatar?: string | null }
export interface CreatorFlags extends CreatorRef {
  /** New mods from them show on Home and get a count. */
  sub?: boolean;
  /** Starred: listed first among your creators. */
  fav?: boolean;
  /** Their mods come first in Browse and always count as trending. */
  prio?: boolean;
  /** Their mods never show. */
  blocked?: boolean;
  /** When a flag last changed (unix ms). */
  at?: number;
  /** Newest mod time already seen (unix s), for the "new from creators you follow" count. */
  seen?: number;
  /** When you stopped following them (unix ms), for Settings' Stopped following list. Following again clears it. */
  unfollowed?: number;
}
export type CreatorFlag = "sub" | "fav" | "prio" | "blocked";
const FLAG_WORDS: Record<CreatorFlag, [(name: string) => string, (name: string) => string]> = {
  sub: [(name) => t("Following {name}", { name }), (name) => t("Stopped following {name}", { name })],
  fav: [(name) => t("Added to favourite creators: {name}", { name }), (name) => t("Removed from favourite creators: {name}", { name })],
  prio: [(name) => t("Prioritized {name}", { name }), (name) => t("Stopped prioritizing {name}", { name })],
  blocked: [(name) => t("Blocked {name}", { name }), (name) => t("Unblocked {name}", { name })],
};
// the same in toasts, which never list names
const FLAG_BRIEF: Record<CreatorFlag, [string, string]> = {
  sub: [t("Followed the creator"), t("Stopped following the creator")],
  fav: [t("Added the creator to favourites"), t("Removed the creator from favourites")],
  prio: [t("Prioritized the creator"), t("Stopped prioritizing the creator")],
  blocked: [t("Blocked the creator and hid their mods"), t("Unblocked the creator")],
};

export const creatorsPref = jsonPref<Record<string, CreatorFlags>>("creators", {});
export const useCreators = () => creatorsPref.use();
export const creatorOf = (id: number | null | undefined): CreatorFlags | undefined => (id ? creatorsPref.get()[String(id)] : undefined);
export const isBlocked = (id: number | null | undefined) => !!creatorOf(id)?.blocked;

const boolPref = (key: string, fallback: boolean) =>
  pref<boolean>(key, fallback, (r) => (r === "1" ? true : r === "0" ? false : undefined), (v) => (v ? "1" : "0"));
/** Creator names show what the creator set on GameBanana: name colour, font and effect, upic, hover avatar, Cubeatar,
 *  hover card style and signature. */
export const creatorStylesPref = boolPref("gb.creatorStyles", true);
export const useCreatorStyles = () => creatorStylesPref.use();
/** A creator's page takes the colours, background and fonts of their GameBanana Uberstyle. */
export const uberstylesPref = boolPref("gb.uberstyles", true);
export const useUberstyles = () => uberstylesPref.use();
/** A creator's page starts with their Patreon, Ko-fi and other support pages, from their profile and the descriptions
 *  of their newest mods. Off, the descriptions aren't read for it. */
export const supportLinksPref = boolPref("gb.supportLinks", true);
export const useSupportLinks = () => supportLinksPref.use();

// ── online lookups gachamod makes by itself (Settings, Feedback and privacy, Online lookups) ──

/** Sharp game icons from the App Store and character portraits from the games' wikis. Off, what is already saved still
 *  shows and the rest falls back to a lettered badge or GameBanana's small icon. */
export const onlinePicturesPref = boolPref("online.pictures", true);
/** The daily refresh of each game's character list from GameBanana, when a game is opened (lib/warmup.ts). */
/** Fetching the extension lists when Settings or Extensions opens (lib/extensions.ts useRepos). */
export const onlineExtensionsPref = boolPref("online.extensions", true);
/** Reading what game updates changed from GitHub, by itself (lib/patches.ts). */
export const onlineGameDataPref = boolPref("online.gameData", true);
/** Reading the supporters list from GitHub once a day for Settings, About (lib/supporters.ts). */
export const onlineSupportersPref = boolPref("online.supporters", true);

/** The quickstart shortcut opens gachamod's window too. Off, only the game comes up (src-tauri background.rs reads
 *  "quickstart.open"). */
/** The sign-in card at the top of the sidebar while nobody is signed in. Signed in, the account always shows. */
export const signInCardPref = boolPref("sidebar.signIn", true);
export const quickstartOpensPref = boolPref("quickstart.open", false);
/** Closing the window keeps gachamod running in the background, with a tray icon (src-tauri background.rs reads
 *  "app.background"). Unset, a close quits, and the next start says once that it could stay (shell/trayTip.ts). */
export const backgroundPref = boolPref("app.background", false);

// ── reloading mods in a running game (lib/reload.ts) ──

/** "Reload the game after each change": brings the game to the front and presses the game's reload key after every change.
 *  Off, changes wait until the player goes back to the game or presses the reload shortcut (gacha-core devtools.rs
 *  reads "reload.afterChange"). */
export const reloadAfterChangePref = boolPref("reload.afterChange", false);
/** "Always load" on the message after an install, and "Load installed mods right away" in Settings: mods that were installed while the game
 *  runs are loaded there without a press, once all downloads are done (lib/reload.ts `loadOnceDone`). */
export const loadInstallsPref = boolPref("reload.installs", false);
/** The app's "Reload mods in game" shortcut, like "F10" or "Ctrl+Alt+R". Empty: no shortcut. */
export const reloadShortcutPref = pref<string>("keys.reloadInGame", "F10", (r) => r, (v) => v);

/** Set by lib/account.ts while the user is signed in to GameBanana: following a creator follows them there too. */
let remoteFollow: ((id: number, on: boolean) => Promise<void>) | null = null;
export function setRemoteFollow(f: typeof remoteFollow) { remoteFollow = f; }

/** How many creators Settings' Stopped following list keeps, newest first. */
const UNFOLLOWED_KEEP = 20;
// an entry with nothing left to remember goes
const emptyFlags = (c: CreatorFlags) => !c.sub && !c.fav && !c.prio && !c.blocked && c.seen === undefined && !c.unfollowed;
/** Take a creator off the Stopped following list in `list` (changed in place). */
function dropUnfollowed(list: Record<string, CreatorFlags>, id: number) {
  const c = list[String(id)];
  if (!c?.unfollowed) return;
  const rest = { ...c };
  delete rest.unfollowed;
  if (emptyFlags(rest)) delete list[String(id)]; else list[String(id)] = rest;
}

/** Turn one flag on or off for a creator, with Undo. Blocking also stops following and prioritizing. The button that
 *  did it shows the new state, so only changes that reach further toast: blocking (their mods vanish), a follow that
 *  goes to GameBanana too, and `say` for a control that goes away (a row in a list). Stopping following puts them on
 *  Settings' Stopped following list. The Undo toast for blocking or stopping following links to that list. `softly`: blocked
 *  with Hide mods from, which says no more than that. */
export function setCreatorFlag(c: CreatorRef, flag: CreatorFlag, on: boolean, say = false, softly = false) {
  const before = creatorsPref.get();
  const list = { ...before };
  const old = list[String(c.id)];
  const next: CreatorFlags = { ...(old ?? {}), id: c.id, name: c.name || old?.name || t("Member {id}", { id: String(c.id) }), avatar: c.avatar ?? old?.avatar ?? null, [flag]: on, at: Date.now() };
  const blocking = flag === "blocked" && on;
  const unfollowing = flag === "sub" && !on && !!old?.sub;
  if (blocking) { next.sub = false; next.prio = false; next.fav = false; }
  if (flag !== "blocked" && on) next.blocked = false;
  if (flag === "prio" && on) next.sub = true;
  if (unfollowing) next.unfollowed = Date.now();
  if (next.sub) delete next.unfollowed;
  if (emptyFlags(next)) delete list[String(c.id)];
  else list[String(c.id)] = next;
  if (unfollowing) {
    const gone = Object.values(list).filter((x) => x.unfollowed && !x.sub).sort((a, b) => b.unfollowed! - a.unfollowed!);
    for (const x of gone.slice(UNFOLLOWED_KEEP)) dropUnfollowed(list, x.id);
  }
  const [yes, no] = FLAG_WORDS[flag];
  const soft = blocking && softly;
  const label = soft ? t("Hid mods from {name}", { name: next.name }) : (on ? yes : no)(next.name);
  const brief = soft ? t("Hid the creator's mods") : FLAG_BRIEF[flag][on ? 0 : 1];
  // where to change it back once the toast is gone
  const where = blocking ? settingPlace("set-creators-blocked") : unfollowing ? settingPlace("set-creators-unfollowed") : undefined;
  const subBefore = !!old?.sub, subAfter = !!list[String(c.id)]?.sub;
  const rf = remoteFollow;
  if (rf && subBefore !== subAfter) {
    // one request per click, and Undo sends the opposite one
    const put = async (v: Record<string, CreatorFlags>, sub: boolean) => { await creatorsPref.set(v); await rf(c.id, sub); };
    void put(list, subAfter);
    const gb = soft ? t("Hid the creator's mods and stopped following them") : blocking ? t("Blocked the creator and unfollowed them on GameBanana") : subAfter ? t("Followed the creator on GameBanana too") : t("Unfollowed the creator on GameBanana too");
    record({ label: t("{label}, on GameBanana too", { label }), brief: gb, place: where, undo: () => put(before, subBefore), redo: () => put(list, subAfter) });
    return;
  }
  void creatorsPref.set(list, label, blocking || say ? brief : undefined, brief, where);
}

/** Take a creator off Settings' Stopped following list, with Undo. */
export function forgetUnfollowed(c: CreatorRef) {
  const list = { ...creatorsPref.get() };
  const old = list[String(c.id)];
  if (!old?.unfollowed) return;
  dropUnfollowed(list, c.id);
  void creatorsPref.set(list, t("Removed {name} from Stopped following", { name: old.name }), t("Removed the creator from the list"));
}

/** Note the newest mod time seen for followed creators (no undo). */
export function markCreatorsSeen(times: Record<string, number>) {
  const list = { ...creatorsPref.get() };
  let changed = false;
  for (const [id, time] of Object.entries(times)) {
    const c = list[id];
    if (c && (c.seen ?? 0) < time) { list[id] = { ...c, seen: time }; changed = true; }
  }
  if (changed) void creatorsPref.set(list);
}

// ── mods hidden from Browse ("Not interested") ──

export const hiddenModsPref = jsonPref<number[]>("browse.hidden", []);
export const useHiddenMods = () => hiddenModsPref.use();
/** Names of the hidden mods by id, so the hidden list can say what they are. Mods hidden before names were kept have none. */
export const hiddenNamesPref = jsonPref<Record<string, string>>("browse.hidden.names", {});
export const useHiddenNames = () => hiddenNamesPref.use();
/** A small copy of each hidden mod's picture by id, and whether it's for adults, so the hidden list can show it. */
export interface HiddenPic { src: string; nsfw: boolean }
export const hiddenPicsPref = jsonPref<Record<string, HiddenPic>>("browse.hidden.pics", {});
export const useHiddenPics = () => hiddenPicsPref.use();
/** What each hidden mod is, by id: For you shows fewer like it (lib/recommend.ts, which looks up the ones hidden before
 *  this was kept). `game` is GameBanana's id of it. */
export interface HiddenTraits { game: number; character: string | null; creator: number | null; kind: GbKind }
export const hiddenTraitsPref = jsonPref<Record<string, HiddenTraits>>("browse.hidden.traits", {});
export async function hideMod(id: number, name: string, hide = true, pic?: HiddenPic | null, traits?: HiddenTraits | null) {
  // the saved lists may still be loading, and setting one before then would replace what was saved
  await Promise.all([hiddenModsPref.ready, hiddenNamesPref.ready, hiddenPicsPref.ready, hiddenTraitsPref.ready]);
  const now = new Set(hiddenModsPref.get());
  if (hide) now.add(id); else now.delete(id);
  // names stay when a mod is shown again, so Undo keeps them; they are pruned the next time something is hidden
  if (hide) {
    const names: Record<string, string> = {};
    for (const [k, v] of Object.entries(hiddenNamesPref.get())) if (now.has(Number(k))) names[k] = v;
    names[String(id)] = name;
    void hiddenNamesPref.set(names);
    const pics: Record<string, HiddenPic> = {};
    for (const [k, v] of Object.entries(hiddenPicsPref.get())) if (now.has(Number(k))) pics[k] = v;
    if (pic) pics[String(id)] = pic;
    void hiddenPicsPref.set(pics);
    const kept: Record<string, HiddenTraits> = {};
    for (const [k, v] of Object.entries(hiddenTraitsPref.get())) if (now.has(Number(k))) kept[k] = v;
    if (traits) kept[String(id)] = traits;
    void hiddenTraitsPref.set(kept);
  }
  // hiding takes the card away, so it toasts with Undo and a link to the list of hidden mods; showing again is plain
  void hiddenModsPref.set([...now], hide ? t("Hid {name} from Browse", { name }) : t("Showing {name} in Browse again", { name }), hide || undefined,
    hide ? t("Hid the mod, and For you shows fewer like it") : t("Showing the mod in Browse again"), hide ? hiddenModsPlace() : undefined);
}
/** Browse's Filters, open on the list of mods you hid (the route's `filters`, read by screens/browse/GbBrowser.tsx). */
const hiddenModsPlace = () => place(t("Browse › Filters › Hidden mods"), () => go({ view: "browse", filters: "hidden" }), t("Opens the list of mods you hid"));
/** Show every hidden mod in Browse again (Undo in the toast). */
export function showAllHiddenMods() {
  if (!hiddenModsPref.get().length) return;
  void hiddenModsPref.set([], t("Showing every hidden mod in Browse again"), true);
}

// ── custom character portraits (a mod preview or an image the user picked), per game ──

export const portraitPref = jsonPref<Record<string, string>>("portraits.custom", {});
/** Key for portraitPref: "<game>:<lowercased name>". */
export const portraitKey = (game: string, name: string) => `${game}:${name.trim().toLowerCase()}`;
export function setCustomPortrait(game: string, name: string, src: string | null) {
  const list = { ...portraitPref.get() };
  const k = portraitKey(game, name);
  if (src) list[k] = src; else delete list[k];
  // the new picture shows where it was picked; going back to the default loses the custom one, so that toasts with Undo
  void portraitPref.set(list, src ? t("New picture for {name}", { name }) : t("{name}'s picture is back to the default", { name }), src ? undefined : true,
    src ? t("Changed the character's picture") : t("Put the default picture back"));
}

// ── which page Mods opens on: the characters or All mods, the one picked last ──

export type ModsStart = "roster" | "all";
// before this was a setting it was kept in the browser's storage: carry that choice over
const legacyStart = (): ModsStart => { try { return localStorage.getItem("gm.mods.start") === "all" ? "all" : "roster"; } catch { return "roster"; } };
export const modsStartPref = pref<ModsStart>("mods.start", legacyStart(), (r) => (r === "roster" || r === "all" ? r : undefined), (v) => v);
