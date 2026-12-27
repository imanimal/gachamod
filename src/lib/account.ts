// Signing in to GameBanana from the app (the account card at the top of the sidebar), so following creators and liking
// mods reach the user's GameBanana account. The user signs in on GameBanana's own page: in Firefox (or a browser built
// on it) when that's the default browser, else in a small window over gachamod. A session Firefox already has is used
// at once. The app never sees the password, and the session cookie stays in Rust (src-tauri commands/account.rs,
// gacha-core gb_account.rs and gb_browser.rs). One click on the account card is all it takes.
// Owner: ACCOUNT area.
import { useSyncExternalStore } from "react";
import { errorText, settings } from "./api";
import { background } from "./clickWait";
import { forgetModPage } from "./gamebanana";
import { record } from "./history";
import { t, tb, tn } from "./i18n";
import { creatorsPref, jsonPref, nsfwPref, pref, ratingChoicesPref, setRemoteFollow, type CreatorFlags, type NsfwMode } from "./prefs";
import { ratingOf } from "./adult";
import { call, listen } from "./tauri";
import { toast } from "../ui/toast";

export interface GbAccount { id: number; name: string; avatar: string | null }
export interface AccountState {
  /** False when sign-in is turned off in Settings. */
  available: boolean;
  user: GbAccount | null;
  /** The browser whose GameBanana session the app uses ("Firefox"), when it came from one. */
  via?: string | null;
  /** The default browser, when signing in can happen there (Firefox and browsers built on it). */
  browser?: string | null;
  /** Everyone signed in here, the one in use among them. `ended`: GameBanana wants them to sign in again. */
  accounts?: Array<GbAccount & { ended?: boolean }>;
  /** GameBanana's sign-in page is open, in the app's window or the browser (UI only). */
  signing?: boolean;
  /** The browser the app waits on for the sign-in (UI only). */
  waitingIn?: string | null;
}

let state: AccountState = { available: false, user: null };
const subs = new Set<() => void>();
export const accountState = () => state;
export function setAccountState(s: AccountState) {
  state = s;
  // following a creator in the app follows them on GameBanana too, while signed in
  setRemoteFollow(s.available && s.user ? followRemote : null);
  subs.forEach((f) => f());
}

/** The setting that turns sign-in off when "0" (read by Rust too). Older versions started with it off; signing in
 *  turns it back on. */
const ON_KEY = "account.gbSignIn";

let started = false;
/** Sign out is running: the account card shows it, so the event it sends gets no toast. */
let leaving = false;
/** An account is being changed: the card shows who it is after. */
let changing = false;
function start() {
  if (started) return;
  started = true;
  call<AccountState>("gb_account").then((s) => {
    setAccountState({ ...s, signing: false });
    if (s.user) void rememberLikes(s.user.id);
    if (s.available && s.user) void matchAdult("start");
  }).catch(() => {});
  void listen<AccountState>("gb-account", (s) => {
    const was = state.user;
    setAccountState({ ...s, signing: false, waitingIn: null });
    if (s.user) void rememberLikes(s.user.id);
    // another account than before: the card shows who it is
    if (s.user && was && s.user.id !== was.id) { void matchAdult("signin"); return; }
    if (s.user && !was && changing) { void matchAdult("signin"); return; }
    if (s.user && !was) {
      if (s.via) toast(t("Signed in to GameBanana through {browser}", { browser: s.via }), false, { label: t("Add account"), run: () => void addAccount() });
      else toast(t("Signed in to GameBanana"));
      void matchAdult("signin");
      void sendPendingLike();
    } else if (!s.user && was && !leaving) toast(t("You're signed out of GameBanana"), false, { label: t("Sign in"), run: () => void signIn() });
  }).catch(() => {});
  // the sign-in window closed without a sign-in: say so, and why when there was an error
  void listen<string | null>("gb-login-closed", (why) => {
    if (!state.signing) return;
    pendingLike = null;
    setAccountState({ ...state, signing: false, waitingIn: null });
    // adding an account was given up: the one in use is still there
    if (state.user && !why) return;
    toast(why ? t("Couldn't finish signing in to GameBanana. {why}", { why: tb(why) }) : t("You're not signed in to GameBanana"), !!why, { label: why ? t("Try again") : t("Sign in"), run: () => void signIn() });
  }).catch(() => {});
}
export const useAccount = () => useSyncExternalStore((f) => { start(); subs.add(f); return () => { subs.delete(f); }; }, () => state);
/** Hear every change to the sign-in state, outside React. */
export function onAccount(f: () => void): () => void { start(); subs.add(f); return () => { subs.delete(f); }; }

interface SignInRoute { route: "done" | "browser" | "window"; browser: string | null }

/** Sign in to GameBanana. A GameBanana session that Firefox (or a browser built on it) already has signs in at once;
 *  otherwise GameBanana's page opens in that browser when it's the default one, and gachamod picks the sign-in up
 *  from there. Any other browser gets GameBanana's page in a small window over gachamod, which closes by itself once
 *  the user is in. `here` goes straight to that window. */
export async function signIn(opts: { here?: boolean } = {}) {
  start();
  try {
    if (!state.available) await settings.set(ON_KEY, "1");
    setAccountState({ ...state, available: true, signing: true, waitingIn: null });
    const r = await call<SignInRoute>("gb_sign_in", opts.here ? { here: true } : {});
    if (r.route === "browser" && r.browser && !state.user) {
      setAccountState({ ...state, signing: true, waitingIn: r.browser });
      toast(t("Sign in on GameBanana's page in {browser}. gachamod signs in with it and comes back to the front", { browser: r.browser }), false,
        { label: t("Sign in here instead"), run: () => void signIn({ here: true }) });
    }
  } catch (e) { pendingLike = null; setAccountState({ ...state, signing: false, waitingIn: null }); toast(errorText(e), true); }
}

/** Sign one more account in, on GameBanana's page in gachamod's window. The one in use stays until that's done. */
export async function addAccount() {
  start();
  try {
    if (!state.available) await settings.set(ON_KEY, "1");
    setAccountState({ ...state, available: true, signing: true, waitingIn: null });
    await call<SignInRoute>("gb_sign_in", { another: true });
  } catch (e) { setAccountState({ ...state, signing: false }); toast(errorText(e), true); }
}

/** Use another account that is signed in here. One whose session ended gets GameBanana's sign-in page. */
export async function switchAccount(id: number) {
  if (state.user?.id === id || changing) return;
  if (state.accounts?.find((a) => a.id === id)?.ended) return addAccount();
  changing = true;
  try { setAccountState({ ...(await background(() => call<AccountState>("gb_switch", { id }))), signing: false }); }
  catch (e) { toast(errorText(e), true); void call<AccountState>("gb_account").then((s) => setAccountState({ ...s, signing: false })).catch(() => {}); }
  finally { changing = false; }
}

/** Sign one of the others out here. */
export async function forgetAccount(id: number) {
  if (state.user?.id === id) return signOut();
  try { setAccountState({ ...(await call<AccountState>("gb_forget_account", { id })), signing: false }); } catch (e) { toast(errorText(e), true); }
}

/** What a Sign in button does, for its hover tip. */
export function signInTip(a: AccountState): string {
  if (a.signing) {
    return a.waitingIn ? t("Waiting for you to sign in on GameBanana's page in {browser}", { browser: a.waitingIn })
      : t("Finish signing in on GameBanana's page");
  }
  return a.browser ? t("Uses your GameBanana sign-in from {browser}, or opens GameBanana's sign-in page there", { browser: a.browser })
    : t("Opens GameBanana's sign-in page over gachamod");
}

export async function signOut() {
  leaving = true;
  try { setAccountState({ ...(await call<AccountState>("gb_sign_out")), signing: false }); } catch (e) { toast(errorText(e), true); }
  finally { leaving = false; }
}

/** Follow or unfollow on GameBanana. Errors are said once and don't undo the app's own follow. */
async function followRemote(id: number, on: boolean): Promise<void> {
  try { await call("gb_follow", { member: id, on }); } catch (e) { toast(on ? t("Couldn't follow the creator: {error}", { error: errorText(e) }) : t("Couldn't unfollow the creator: {error}", { error: errorText(e) }), true); }
}

// ── content settings ──

/** "Mods for adults" follows the content settings on the member's GameBanana account (Settings, GameBanana, Mods for adults). */
export const matchGbAdultPref = pref<boolean>("gb.matchAdult", true, (r) => (r === "1" ? true : r === "0" ? false : undefined), (v) => (v ? "1" : "0"));
/** What GameBanana's settings gave last time, so a change made in the app stays until the one there changes. */
const gbAdultSeenPref = pref<string>("gb.adultSeen", "", (r) => r, (v) => v);
const MODES: readonly string[] = ["hide", "blur", "show"];
const MATCHED: Record<NsfwMode, string> = {
  hide: t("Mods for adults: hidden, to match your GameBanana settings"),
  blur: t("Mods for adults: blurred, to match your GameBanana settings"),
  show: t("Mods for adults: shown, to match your GameBanana settings"),
};

/** What GameBanana's choices for each rating come to here: "warn" blurs. Only ratings that differ from what they'd
 *  follow anyway (the main switch for ratings for adults, Show for the others) are kept. */
function choicesFrom(mode: NsfwMode, ratings: Record<string, string> | undefined): Partial<Record<string, NsfwMode>> {
  const out: Partial<Record<string, NsfwMode>> = {};
  for (const [key, b] of Object.entries(ratings ?? {})) {
    const r = ratingOf(key);
    const v: NsfwMode | null = b === "warn" ? "blur" : b === "hide" || b === "show" ? b : null;
    if (r && v && v !== (r.adult ? mode : "show")) out[key] = v;
  }
  return out;
}

/** Bring "Mods for adults" in line with the member's GameBanana content settings, rating by rating. At start it only
 *  acts when they changed there since last time; signing in always looks, but GameBanana's untouched defaults change
 *  nothing unless the person just turned matching on. */
async function matchAdult(when: "start" | "signin" | "asked") {
  try {
    await Promise.all([matchGbAdultPref.ready, gbAdultSeenPref.ready, nsfwPref.ready]);
    if (!matchGbAdultPref.get() || !state.user) return;
    const r = await background(() => call<{ mode: string; untouched: boolean; ratings?: Record<string, string> } | null>("gb_content_settings"));
    if (!r || !MODES.includes(r.mode)) return;
    const mode = r.mode as NsfwMode;
    const choices = choicesFrom(mode, r.ratings);
    const sig = JSON.stringify([mode, choices]);
    const seen = when === "start" ? gbAdultSeenPref.get() : "";
    // older versions kept the mode alone
    if (sig === seen || (seen === mode && !Object.keys(choices).length)) return;
    await gbAdultSeenPref.set(sig);
    if (r.untouched && !seen && when !== "asked") return;
    const now = ratingChoicesPref.get();
    if (mode === nsfwPref.get() && JSON.stringify(now) === JSON.stringify(choices)) return;
    await ratingChoicesPref.set(choices);
    // a change past the switch the person used (or none at all, at start): say it
    await nsfwPref.set(mode, MATCHED[mode], true);
  } catch { /* the app's setting stays as it is */ }
}

/** Turn matching on or off. Turning it on while signed in matches right away. */
export async function setMatchGbAdult(on: boolean) {
  await matchGbAdultPref.set(on, on ? t("Mods for adults follow your GameBanana settings") : t("Mods for adults no longer follow GameBanana"));
  if (on) await matchAdult("asked");
}

/** Mods the user liked or thanked, as the app last knew it (GameBanana doesn't tell guests, and this keeps the
 *  buttons right before it answers). Subscriptions are gachamod's own list (lib/subscriptions.ts). */
const likedPref = jsonPref<number[]>("gb.liked", []);
const thankedPref = jsonPref<number[]>("gb.thanked", []);
export const useLiked = (modId: number) => likedPref.use().includes(modId);
export const isLiked = (modId: number) => likedPref.get().includes(modId);
/** Every mod the member liked, as the app knows it. */
export const useLikedIds = () => likedPref.use();
export const useThanked = (modId: number) => thankedPref.use().includes(modId);

/** The lists of the accounts not in use, by member id, and whose the ones above are. */
const otherLikesPref = jsonPref<Record<string, { liked: number[]; thanked: number[] }>>("gb.likesOf", {});
const likesOwnerPref = pref<string>("gb.likesOwner", "", (r) => r, (v) => v);
/** Another member signed in: the hearts are theirs from now on. */
async function rememberLikes(id: number) {
  await Promise.all([likedPref.ready, thankedPref.ready, otherLikesPref.ready, likesOwnerPref.ready]);
  const owner = likesOwnerPref.get(), next = String(id);
  if (owner === next) return;
  await likesOwnerPref.set(next);
  // the first account ever known here: the lists are its own
  if (!owner) return;
  const { [next]: theirs, ...rest } = otherLikesPref.get();
  await otherLikesPref.set({ ...rest, [owner]: { liked: likedPref.get(), thanked: thankedPref.get() } });
  await Promise.all([likedPref.set(theirs?.liked ?? []), thankedPref.set(theirs?.thanked ?? [])]);
}

async function mark(p: typeof likedPref, modId: number, on: boolean) {
  if (p.get().includes(modId) === on) return;
  const list = p.get().filter((x) => x !== modId);
  await p.set(on ? [...list, modId] : list);
}

/** What the signed-in member did on a mod, as GameBanana says. Null fields weren't in its answer. */
export interface ModMe {
  liked: boolean | null; subscribed: boolean | null; thanked: boolean | null;
  /** The member made it: GameBanana offers no like, subscribe or thanks on your own mod. */
  own: boolean | null;
  points: number | null;
  /** The first thanks of the day is free: GameBanana pays the points. */
  freeThank: boolean | null;
}

/** Ask GameBanana what the member did on a mod, and correct what the app remembers. Null when signed out or it
 *  couldn't ask (the remembered state stays). */
export async function modMe(modId: number): Promise<ModMe | null> {
  if (!state.available || !state.user) return null;
  try {
    const me = await call<ModMe>("gb_mod_me", { modId });
    if (me.liked !== null) await mark(likedPref, modId, me.liked);
    if (me.thanked !== null) await mark(thankedPref, modId, me.thanked);
    return me;
  } catch { return null; }
}

/** Like a mod on GameBanana, or take the like back. Undo sends the opposite. */
export async function likeMod(modId: number, name: string, on: boolean) {
  const put = async (v: boolean) => {
    await call("gb_like", { modId, on: v });
    forgetModPage(modId);
    await mark(likedPref, modId, v);
  };
  try {
    await put(on);
    // the Like button shows it: no toast
    record({
      label: on ? t("Liked {name} on GameBanana", { name }) : t("Took back the like on {name} on GameBanana", { name }),
      brief: on ? t("Liked the mod on GameBanana") : t("Took back the like on GameBanana"),
      undo: () => put(!on), redo: () => put(on),
    }, true);
  } catch (e) { toast(errorText(e), true); }
}

/** A mod on this long (seconds) without a like gets a heart that beats now and then (mod cards, the mod drawer). */
export const LIKE_NUDGE_AFTER_S = 3 * 24 * 3600;

/** A like asked for while signed out. It goes out once the sign-in finishes, so one click on a heart is enough. */
let pendingLike: { modId: number; name: string } | null = null;

async function sendPendingLike() {
  const p = pendingLike;
  pendingLike = null;
  if (!p) return;
  // liked on GameBanana's site before, or the member's own mod: nothing to send
  const me = await modMe(p.modId);
  if (me?.liked || me?.own) return;
  await likeMod(p.modId, p.name, true);
}

/** Like a mod, or take the like back. Signed out, it signs in to GameBanana first and likes the mod after. */
export async function toggleLike(modId: number, name: string) {
  if (state.available && state.user) return likeMod(modId, name, !likedPref.get().includes(modId));
  pendingLike = { modId, name };
  await signIn();
}

/** Mods whose like GameBanana was asked about this session, as "member:mod". */
const askedLike = new Set<string>();
const likeQueue: number[] = [];
let likeAsking = 0;
/** Ask GameBanana whether the member liked a mod, once a session and two at a time, so a card's heart also shows a
 *  like made on GameBanana's site. Does nothing while signed out. */
export function checkLiked(modId: number) {
  const key = state.available && state.user ? `${state.user.id}:${modId}` : null;
  if (!key || askedLike.has(key)) return;
  askedLike.add(key);
  likeQueue.push(modId);
  pumpLikes();
}
function pumpLikes() {
  while (likeAsking < 2 && likeQueue.length) {
    likeAsking++;
    void modMe(likeQueue.shift()!).finally(() => { likeAsking--; pumpLikes(); });
  }
}

/** Thank a mod's creator on GameBanana with `points` of the member's points (`free`: the first thanks of the day,
 *  which GameBanana pays for). It can't be taken back, so it isn't in Undo. True when GameBanana took it. */
export async function thankMod(modId: number, points: number, free = false): Promise<boolean> {
  try {
    await call("gb_thank", { modId, points });
    forgetModPage(modId);
    await mark(thankedPref, modId, true);
    toast(free ? t("Thanked the creator") : tn(points, "Thanked the creator with {n} point", "Thanked the creator with {n} points"));
    return true;
  } catch (e) { toast(errorText(e), true); return false; }
}

/** Follow in the app everyone the user follows on GameBanana (read only on GameBanana's side). One Undo step. */
export async function importFollowing() {
  try {
    const people = await call<GbAccount[]>("gb_following");
    const before = creatorsPref.get();
    const list: Record<string, CreatorFlags> = { ...before };
    let n = 0;
    for (const p of people) {
      const old = list[String(p.id)];
      if (old?.sub || old?.blocked) continue;
      list[String(p.id)] = { ...(old ?? {}), id: p.id, name: p.name, avatar: p.avatar ?? old?.avatar ?? null, sub: true, at: Date.now() };
      n++;
    }
    if (!n) { toast(people.length ? t("You already follow all of them here") : t("You don't follow anyone on GameBanana yet")); return; }
    // set without pushing back to GameBanana: they're followed there already
    await creatorsPref.set(list);
    record({ label: tn(n, "Followed {n} creator from GameBanana", "Followed {n} creators from GameBanana"), undo: () => creatorsPref.set(before), redo: () => creatorsPref.set(list) });
  } catch (e) { toast(errorText(e), true); }
}
