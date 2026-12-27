// Mods for adults: what each of GameBanana's content ratings does here (hide, blur or show), and what a given mod
// gets from that. Every screen asks `adultView` (or `useAdult` in React) instead of reading a mod's mark itself.
//
// The main switch (Settings, GameBanana, Mods for adults: Hide, Blur, Show) sets every rating for adults at once.
// Under it, By rating sets each of GameBanana's ratings apart, the way a GameBanana account does; signed in, the app
// copies the account's choices (lib/account.ts). Ratings that aren't about adults (violence, alcohol, flashing
// lights) show unless set otherwise.
//
// GameBanana's lists don't say which ratings a mod has, only how a guest sees it: "show" (unrated, or only ratings
// guests see), "warn" (skimpy attire, sexual themes or content, lewd poses) or "hide" (nudity, fetish content,
// intense violence, a rating still pending). Until a mod's own ratings are known, it gets the strictest choice among the ratings it could
// have. When those choices differ (skimpy attire shown, nudity hidden), its page is read in the background to learn
// its ratings, kept on this PC, and it changes to what they say. Owner: skeleton.
import { useMemo, useSyncExternalStore } from "react";
import { adultPresetOf, fineModsPref, nsfwPref, ratingChoicesPref, type NsfwMode } from "./prefs";
import { t } from "./i18n";

export type RatingKey = "sa" | "st" | "sc" | "lp" | "pn" | "nu" | "ft" | "rp" | "cp" | "bg" | "iv" | "au" | "tu" | "du" | "ps";

export interface Rating {
  key: RatingKey;
  label: string;
  /** What GameBanana means by it, for the tip. */
  about: string;
  /** About adults: the main switch sets it. */
  adult: boolean;
  /** How GameBanana shows it to guests (its Member/UiConfig defaults), which decides a list's "show", "warn" or
   *  "hide": a mod gets the strictest of its ratings'. */
  guest: "show" | "warn" | "hide";
}

/** GameBanana's content ratings (Mod/ListFilterConfig, Generic_ContentRatings), adult ones first. */
export const RATINGS: readonly Rating[] = [
  { key: "sa", label: t("Skimpy attire"), about: t("Revealing outfits like swimsuits and lingerie"), adult: true, guest: "warn" },
  { key: "lp", label: t("Lewd angles and poses"), about: t("Pictures framed or posed to be suggestive"), adult: true, guest: "warn" },
  { key: "st", label: t("Sexual themes"), about: t("Sexual jokes, references or innuendo, with nothing explicit"), adult: true, guest: "warn" },
  { key: "sc", label: t("Sexual content"), about: t("Sexual acts, shown or described"), adult: true, guest: "warn" },
  { key: "pn", label: t("Partial nudity"), about: t("Some nudity, like bare chests or buttocks"), adult: true, guest: "hide" },
  { key: "nu", label: t("Full nudity"), about: t("Full nudity, including genitals"), adult: true, guest: "hide" },
  { key: "ft", label: t("Fetish content"), about: t("Content made for a fetish"), adult: true, guest: "hide" },
  { key: "rp", label: t("Rating pending"), about: t("GameBanana hasn't confirmed this mod's ratings yet, so it could be anything"), adult: true, guest: "hide" },
  { key: "cp", label: t("Crude or profane"), about: t("Swearing and crude humour"), adult: false, guest: "show" },
  { key: "bg", label: t("Blood and gore"), about: t("Blood, wounds and gore"), adult: false, guest: "show" },
  { key: "iv", label: t("Intense violence"), about: t("Graphic or intense violence"), adult: false, guest: "hide" },
  { key: "au", label: t("Alcohol use"), about: t("Drinking alcohol"), adult: false, guest: "show" },
  { key: "tu", label: t("Tobacco use"), about: t("Smoking and tobacco"), adult: false, guest: "show" },
  { key: "du", label: t("Drug use"), about: t("Drugs and drug use"), adult: false, guest: "show" },
  { key: "ps", label: t("Flashing lights and patterns"), about: t("Flashing lights or patterns that can trouble people with photosensitive epilepsy"), adult: false, guest: "show" },
];
const BY_KEY = new Map(RATINGS.map((r) => [r.key, r]));
export const ratingOf = (key: string): Rating | undefined => BY_KEY.get(key as RatingKey);
const ADULT = RATINGS.filter((r) => r.adult).map((r) => r.key);
const ALL = RATINGS.map((r) => r.key);
/** What a mod a list shows guests this way could be rated. */
const SHOWN = RATINGS.filter((r) => r.guest === "show").map((r) => r.key);
const WARNED = RATINGS.filter((r) => r.guest !== "hide").map((r) => r.key);

/** Choices set apart from the main switch are in ratingChoicesPref (lib/prefs.ts). A rating for adults left out
 *  follows the main switch (setNsfw clears them); any other left out shows. */
type Choices = Partial<Record<string, NsfwMode>>;

const MODES: readonly NsfwMode[] = ["hide", "blur", "show"];
const strictness = (m: NsfwMode) => MODES.length - 1 - MODES.indexOf(m);
const strictest = (list: NsfwMode[]): NsfwMode => list.reduce<NsfwMode>((a, b) => (strictness(b) > strictness(a) ? b : a), "show");

/** What rating `key` does now. */
export function ratingChoice(key: RatingKey, main = nsfwPref.get(), choices: Choices = ratingChoicesPref.get()): NsfwMode {
  const set = choices[key];
  if (set && MODES.includes(set)) return set;
  return ratingOf(key)?.adult ? main : "show";
}

/** Set one rating apart from the main switch, with Undo. Setting it back to what it would follow removes it. */
export function setRatingChoice(key: RatingKey, v: NsfwMode) {
  const r = ratingOf(key);
  if (!r) return;
  const next = { ...ratingChoicesPref.get() };
  if (v === (r.adult ? nsfwPref.get() : "show")) delete next[key];
  else next[key] = v;
  void ratingChoicesPref.set(next, t("{rating}: {choice}", { rating: r.label, choice: choiceLabel(v) }));
}

/** Ratings for adults set one by one in a way none of the quick choices matches: the main switch then shows none
 *  picked. */
export const adultSetApart = (main = nsfwPref.get(), choices: Choices = ratingChoicesPref.get()) => adultPresetOf(main, choices) === "custom";

const CHOICE: Record<NsfwMode, string> = { hide: t("Hide"), blur: t("Blur"), show: t("Show") };
export const choiceLabel = (v: NsfwMode) => CHOICE[v];

// ── a mod's ratings, once known ──

const KEY = "gm.gb.ratings";
/** Mods whose ratings are kept: the newest this many. */
const KEEP = 4000;
let known: Map<number, RatingKey[]> | null = null;
let version = 0;
const subs = new Set<() => void>();
// ratings come in one page at a time while a list fills, and every card, tile and thumbnail draws again with them: the
// ones that come within a moment of each other are told together
const TELL_MS = 250;
let telling: ReturnType<typeof setTimeout> | undefined;
const emit = () => { telling ??= setTimeout(() => { telling = undefined; version++; subs.forEach((f) => f()); }, TELL_MS); };

// ratings read in the other window (the menu over the game)
if (typeof window !== "undefined") window.addEventListener("storage", (e) => { if (e.key === KEY) { known = null; emit(); } });

function knownMap(): Map<number, RatingKey[]> {
  if (known) return known;
  known = new Map();
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? "[]") as unknown;
    if (Array.isArray(raw)) for (const e of raw) {
      if (Array.isArray(e) && typeof e[0] === "number" && Array.isArray(e[1])) known.set(e[0], (e[1] as string[]).filter((k): k is RatingKey => BY_KEY.has(k as RatingKey)));
    }
  } catch { /* storage off or spoiled: start empty */ }
  return known;
}

let saveSoon: ReturnType<typeof setTimeout> | undefined;
function save() {
  clearTimeout(saveSoon);
  saveSoon = setTimeout(() => {
    try { localStorage.setItem(KEY, JSON.stringify([...knownMap()].slice(-KEEP))); } catch { /* storage full or off */ }
  }, 500);
}

/** Note a mod's ratings, read from its page (`_aContentRatings` keys). */
export function noteRatings(id: number, keys: readonly string[]) {
  const m = knownMap();
  const clean = keys.filter((k): k is RatingKey => BY_KEY.has(k as RatingKey)).sort();
  const had = m.get(id);
  if (had && had.join() === clean.join()) return;
  m.delete(id);
  m.set(id, clean);
  save();
  emit();
}

/** A mod's ratings when known. */
export const knownRatings = (id: number): readonly RatingKey[] | undefined => knownMap().get(id);

// pages read to learn ratings, two at a time and with a breath between them: GameBanana turns away a PC that asks for
// hundreds at once
const waiting: number[] = [];
const asked = new Set<number>();
const BREATH_MS = 400;
/** GameBanana didn't answer: nothing is asked for this long. */
const REST_MS = 60_000;
let running = 0, restUntil = 0;
/** `first`: it's on screen, so it goes before the ones read ahead. */
function learn(id: number, first = true) {
  if (Date.now() < restUntil) return;
  if (asked.has(id)) {
    const at = first ? waiting.indexOf(id) : -1;
    if (at > 0) { waiting.splice(at, 1); waiting.unshift(id); }
    return;
  }
  asked.add(id);
  if (first) waiting.unshift(id); else waiting.push(id);
  pump();
}
function pump() {
  while (running < 2 && waiting.length) {
    const id = waiting.shift()!;
    running++;
    // the page notes the ratings itself (lib/gamebanana.ts)
    void import("./gamebanana").then((gb) => gb.modPage(id)).catch(() => {
      // ask for these again later
      restUntil = Date.now() + REST_MS;
      for (const x of [id, ...waiting.splice(0)]) asked.delete(x);
    }).finally(() => setTimeout(() => { running--; pump(); }, BREATH_MS));
  }
}

/** Read the ratings of the player's own mods ahead, whatever the setting is now, so hiding them later is instant. */
export function learnRatings(list: readonly AdultInfo[]) {
  for (const m of list) if (m.id && !knownRatings(m.id)) learn(m.id, false);
}

// ── what a mod gets ──

/** What's known about a mod for this: GameBanana's list fields, or an installed mod's mark. */
export interface AdultInfo {
  /** GameBanana's mod id, for its ratings once known. */
  id?: number | null;
  name?: string;
  /** Marked for adults: GameBanana's mark, any rating, or marked by hand. */
  nsfw: boolean;
  /** How GameBanana shows it to guests, from a list. Unset for mods in the library and older lists. */
  rated?: "show" | "warn" | "hide";
  /** Its ratings, from its page. */
  ratings?: readonly string[];
  /** The list can't say whether it's rated (GameBanana's Mod/Multi). */
  unsure?: boolean;
  /** The player's own mod, by its id in the library. Nothing known about it then means it could be anything. */
  own?: string;
}

/** An own mod nothing is known about: no rating, no mark, no telling name, and the player didn't say it's fine. */
export const unrated = (m: AdultInfo, fine: readonly string[] = fineModsPref.get()) =>
  m.own !== undefined && !m.nsfw && !fine.includes(m.own) && !(m.name && adultName(m.name)) && !(m.id && knownRatings(m.id));

// Until the player's choices are read, a mod that could be for adults stays hidden: the choices come in one by one, and
// between two of them a picture could show that shouldn't.
let read: Promise<void> | null = null;
let isRead = false;
function choicesRead(): boolean {
  read ??= Promise.all([nsfwPref.ready, ratingChoicesPref.ready, fineModsPref.ready]).then(() => { isRead = true; version++; subs.forEach((f) => f()); });
  return isRead;
}

/** Words in a mod's name that mean it's for adults, for mods GameBanana didn't mark. */
const ADULT_WORDS = new Set(["nsfw", "nude", "nudity", "naked", "topless", "lewd", "hentai", "ecchi", "lingerie", "underwear", "bikini", "r18", "18+", "uncensored", "sexy", "porn"]);
export const adultName = (name: string) => name.toLowerCase().split(/[^a-z0-9+]+/).some((w) => ADULT_WORDS.has(w));

/** The ratings a mod has, or could have when they aren't known yet, and whether they're known. */
function possible(m: AdultInfo, fine?: readonly string[]): { keys: readonly RatingKey[]; sure: boolean } {
  // what the player said about their own mod goes before everything
  if (m.own !== undefined && (fine ?? fineModsPref.get()).includes(m.own)) return { keys: [], sure: true };
  if (unrated(m, fine)) return { keys: ADULT, sure: false };
  const page = m.ratings?.filter((k): k is RatingKey => BY_KEY.has(k as RatingKey));
  const kept = m.id ? knownRatings(m.id) : undefined;
  const sure = page ?? kept;
  // a name that says it's for adults counts whatever the ratings say: GameBanana's ratings come from the creator
  const named = !!m.name && adultName(m.name);
  // so does the mark on an installed mod GameBanana has no rating for: the player set it
  const marked = named || (m.nsfw && m.rated === undefined && !sure?.length);
  if (sure) return { keys: marked && !sure.some((k) => ADULT.includes(k)) ? [...sure, ...ADULT] : sure, sure: !marked };
  if (m.rated === "hide") return { keys: ALL, sure: false };
  if (m.rated === "warn") return { keys: WARNED, sure: false };
  if (m.rated === "show") return { keys: named ? [...SHOWN, ...ADULT] : m.nsfw ? SHOWN : [], sure: !named && !m.nsfw };
  return { keys: m.nsfw || named || m.unsure ? ADULT : [], sure: !m.nsfw && !named && !m.unsure };
}

/** What a mod gets: hidden, blurred or shown. A mod whose ratings would decide it and aren't known yet gets the
 *  strictest it could, and its page is read to learn them. */
export function adultView(m: AdultInfo, main?: NsfwMode, choices?: Choices, fine?: readonly string[]): NsfwMode {
  const { keys, sure } = possible(m, fine);
  if (!keys.length) return "show";
  if (main === undefined || choices === undefined) {
    if (!choicesRead()) return "hide";
    main ??= nsfwPref.get();
    choices ??= ratingChoicesPref.get();
  }
  const each = keys.map((k) => ratingChoice(k, main, choices));
  const view = strictest(each);
  if (!sure && m.id && (each.some((v) => v !== view) || (view !== "show" && unrated(m, fine)))) learn(m.id);
  // a list that can't say whether a mod is rated (Mod/Multi): its page is read, and until then it stays out only
  // where something rated would; blurred by GameBanana's old mark alone
  if (m.unsure && !m.nsfw && !(m.id && knownRatings(m.id))) {
    if (m.id) learn(m.id);
    return view === "hide" ? "hide" : "show";
  }
  return view;
}

/** The mods that show clearly, then the blurred ones, both in the order they were. */
export const clearFirst = <T extends AdultInfo>(mods: readonly T[], view: (m: T) => NsfwMode = adultView): T[] =>
  [...mods.filter((m) => view(m) === "show"), ...mods.filter((m) => view(m) !== "show")];

/** Whether a mod is for adults at all, whatever the settings: a rating for adults, GameBanana's mark, or its name. For
 *  picks that should never be one (the mod of the day). */
export function isAdult(m: AdultInfo): boolean {
  if (unrated(m)) return false;
  const { keys } = possible(m);
  return m.nsfw && !keys.length ? true : keys.some((k) => ADULT.includes(k));
}

const sub = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };

/** `adultView` for React: the screen draws again when the settings change or a mod's ratings come in. The function
 *  stays the same until then, so it can sit in a memo's list. */
export function useAdult(): (m: AdultInfo) => NsfwMode {
  const main = nsfwPref.use();
  const choices = ratingChoicesPref.use();
  const fine = fineModsPref.use();
  const v = useSyncExternalStore(sub, () => version);
  return useMemo(() => (m: AdultInfo) => (choicesRead() ? adultView(m, main, choices, fine) : adultView(m)), [main, choices, fine, v]); // eslint-disable-line react-hooks/exhaustive-deps
}
