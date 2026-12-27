// The app's language. English text is the key: t("View mods") looks the words up in the picked language's catalog
// (zh-CN.json and the rest beside this file) and falls back to the English when a line has no translation yet.
// The language is fixed for a page load: picking another one saves it and reloads the window, so text built at
// import time is right too. Messages from the backend arrive in English; tb() translates them by the patterns in
// backend.ts. Each translated line remembers its English, so code that goes by a message's words (lib/places.ts,
// toast helpers) still works: english(text) gives the words back. docs/i18n.md has the rules for adding text.
import { createElement, Fragment, type ReactNode } from "react";

export type Lang = "en" | "zh-CN" | "zh-TW" | "ja" | "ko" | "es" | "pt-BR" | "ru";
/** What the Language setting holds: a language, or "auto" to follow Windows. */
export type LangChoice = Lang | "auto";

/** Every language, named in itself, in the order the picker lists them. */
export const LANGS: Array<{ id: Lang; name: string; english: string }> = [
  { id: "en", name: "English", english: "English" },
  { id: "zh-CN", name: "简体中文", english: "Chinese (Simplified)" },
  { id: "zh-TW", name: "繁體中文", english: "Chinese (Traditional)" },
  { id: "ja", name: "日本語", english: "Japanese" },
  { id: "ko", name: "한국어", english: "Korean" },
  { id: "es", name: "Español", english: "Spanish" },
  { id: "pt-BR", name: "Português (Brasil)", english: "Portuguese (Brazil)" },
  { id: "ru", name: "Русский", english: "Russian" },
];

type Plural = Partial<Record<Intl.LDMLPluralRule, string>>;
type Entry = string | Plural;
export type Catalog = Record<string, Entry>;
// only the language in use is loaded (each catalog is about 400 KB); modules that import this wait for it. Each comes
// in as one string for JSON.parse, which starts faster than the same catalog as a script object.
const CATALOGS: Record<Exclude<Lang, "en">, () => Promise<{ default: string }>> = {
  "zh-CN": () => import("./zh-CN.json?raw"), "zh-TW": () => import("./zh-TW.json?raw"), ja: () => import("./ja.json?raw"), ko: () => import("./ko.json?raw"),
  es: () => import("./es.json?raw"), "pt-BR": () => import("./pt-BR.json?raw"), ru: () => import("./ru.json?raw"),
};

const KEY = "gm.lang";
const isLang = (v: unknown): v is Lang => LANGS.some((l) => l.id === v);

/** The language Windows (or the browser, for the demo) uses, if gachamod has it. */
export function systemLang(): Lang {
  const list = typeof navigator === "undefined" ? [] : navigator.languages?.length ? navigator.languages : [navigator.language];
  for (const raw of list) {
    const tag = (raw ?? "").toLowerCase();
    if (tag === "zh" || tag.startsWith("zh-cn") || tag.startsWith("zh-sg") || tag.startsWith("zh-hans")) return "zh-CN";
    if (tag.startsWith("zh")) return "zh-TW"; // Taiwan, Hong Kong, Macau, zh-Hant
    if (tag.startsWith("ja")) return "ja";
    if (tag.startsWith("ko")) return "ko";
    if (tag.startsWith("es")) return "es";
    if (tag.startsWith("pt")) return "pt-BR";
    if (tag.startsWith("ru")) return "ru";
    if (tag.startsWith("en")) return "en";
  }
  return "en";
}

/** The language picked in this window and saved, if one was. */
export function pickedLang(): LangChoice | null {
  try { const v = localStorage.getItem(KEY); if (v === "auto" || isLang(v)) return v; } catch { /* storage blocked */ }
  return null;
}

// gachamod setup starts with fresh storage each run; src-setup passes the app's language in (main.rs run)
const setupLang = (): LangChoice | null => {
  const v = (globalThis as { __GM_SETUP__?: { lang?: unknown } }).__GM_SETUP__?.lang;
  return v === "auto" || isLang(v) ? v : null;
};

function readChoice(): LangChoice {
  return pickedLang() ?? setupLang() ?? "auto";
}

let choice: LangChoice = readChoice();
/** The language in use for this page load. */
export const lang: Lang = choice === "auto" ? systemLang() : choice;
// English needs neither the catalog nor the backend patterns. Both load here, before anything renders, because t and
// tb run during the first render
const [catalog, BACKEND]: [Catalog, string[]] = lang === "en" ? [{}, []] : await Promise.all([
  CATALOGS[lang]().then((m) => JSON.parse(m.default) as Catalog).catch((): Catalog => ({})),
  import("./backend").then((m) => m.BACKEND).catch((): string[] => []),
]);
const plurals = new Intl.PluralRules(lang);
const enPlurals = new Intl.PluralRules("en");
const numbers = new Intl.NumberFormat(lang, { maximumFractionDigits: 2 });

/** The Language setting as saved ("auto" follows Windows). */
export const langChoice = (): LangChoice => choice;

/** Save a language and reload the window in it. The settings value is kept too, so it travels with a settings export. */
export function setLangChoice(v: LangChoice, save?: (v: LangChoice) => Promise<void> | void) {
  if (v === choice) return;
  choice = v;
  try { localStorage.setItem(KEY, v); } catch { /* storage blocked: it applies for this run only */ }
  void Promise.resolve(save?.(v)).catch(() => {}).finally(() => location.reload());
}

/** At start: when the saved setting disagrees with this window's copy (a settings import, cleared storage, a pick in
 *  gachamod setup), take the setting and reload once. True when the window is reloading. */
export function adoptSavedChoice(saved: string | null | undefined): boolean {
  if (saved !== "auto" && !isLang(saved)) return false;
  if (saved === choice) return false;
  setLangChoice(saved);
  return true;
}

// ── lookups ──

export type Params = Record<string, string | number>;

const back = new Map<string, string>();
/** Keep the English for a translated line, so english() can give it back. Bounded, oldest out first. */
function remember(shown: string, en: string) {
  if (shown === en) return;
  if (back.size > 2000) back.delete(back.keys().next().value as string);
  back.set(shown, en);
}

const show = (v: string | number) => (typeof v === "number" ? numbers.format(v) : v);
function fill(s: string, params?: Params): string {
  if (!params) return s;
  return s.replace(/\{(\w+)\}/g, (m, k: string) => (k in params ? show(params[k]) : m));
}

function lookup(key: string, n?: number): string | undefined {
  const e = catalog[key];
  if (typeof e === "string") return e || undefined;
  if (e && typeof e === "object") return (n !== undefined ? e[plurals.select(n)] : undefined) ?? e.other;
  return undefined;
}

/** A line in the user's language: t("Turned off {n} mods", { n: 3 }). The English is the key, so write it exactly
 *  as English readers should see it. Placeholders are {name}; numbers get the language's digit grouping. */
export function t(key: string, params?: Params): string {
  if (lang === "en") return fill(key, params);
  const out = fill(lookup(key) ?? key, params);
  remember(out, fill(key, params));
  return out;
}

/** A line that changes with a count: tn(n, "{n} mod", "{n} mods"). The plural form is the key; `{n}` is the count. */
export function tn(n: number, one: string, other: string, params?: Params): string {
  const p = { ...params, n };
  const en = fill(enPlurals.select(n) === "one" ? one : other, p);
  if (lang === "en") return en;
  const hit = lookup(other, n);
  const out = hit ? fill(hit, p) : en;
  remember(out, en);
  return out;
}

/** Like t, but placeholders can be elements: tx("Press {key} in game", { key: <Kbd>F7</Kbd> }). */
export function tx(key: string, params: Record<string, ReactNode>): ReactNode {
  const s = lang === "en" ? key : lookup(key) ?? key;
  const parts: ReactNode[] = [];
  let last = 0;
  for (const m of s.matchAll(/\{(\w+)\}/g)) {
    if (!(m[1] in params)) continue;
    if (m.index > last) parts.push(s.slice(last, m.index));
    const v = params[m[1]];
    parts.push(typeof v === "number" ? numbers.format(v) : v);
    last = m.index + m[0].length;
  }
  if (last < s.length) parts.push(s.slice(last));
  return createElement(Fragment, null, ...parts);
}

/** Chinese and Japanese end a sentence with 。 and put no space before the next one. */
const fullStop = lang === "zh-CN" || lang === "zh-TW" || lang === "ja";
/** What goes between two sentences. */
export const sentenceGap = fullStop ? "" : " ";

/** Separately translated sentences as one text: joined by a space, or by nothing in Chinese and Japanese. */
export const sentences = (parts: string[]): string => parts.join(sentenceGap);

/** Lines without their full stops as one text: "A. B" in English, "A。B" in Chinese. `end` adds the last stop. */
export const stops = (parts: string[], end = false): string => {
  const stop = fullStop ? "。" : ". ";
  return parts.join(stop) + (end && parts.length ? stop.trimEnd() : "");
};

/** The English a translated line came from, or the text itself. For code that goes by a message's words. */
export const english = (text: string): string => back.get(text) ?? text;

// ── messages from the backend ──

// What a placeholder holds goes by its name. One that isn't in these lists holds a name somebody gave (a mod, a profile,
// a folder, a file), a key or a number, and shows as it is: a profile called "Home" isn't the page, nor is the Home key.
/** Another message of the backend, or Windows' own words. */
const MESSAGE = /^(?:e|err|error|message|reason)$/;
/** The app's own words or a game's name: "an hour", "The game", "Genshin Impact". */
const OURS = /^(?:does|game|manager|provider|site|wait|what)$/;
/** Names in a list: "a.dds, b.dds, and 2 more". */
const LIST = /^(?:files|folders|inis|list|mods|parts|sections|slots)$/;
/** Lists of names the word "and" is never in: ini files, sections, texture slots. */
const NO_AND = /^(?:inis|list|sections|slots)$/;
/** What the backend writes in place of a name it doesn't know. */
const NAMELESS = new Set(["the mod", "That mod", "the skin showing", "the fixer", "the game's exe"]);

/** `around`: for a pattern with another message in it, what comes before that message (`head`, then the fixed words
 *  `gap`) and after it (`tail`). */
interface Pattern { key: string; names: string[]; re: RegExp; around?: { head: RegExp; gap: string; tail: string } }
// a placeholder never runs past the end of a sentence, so "Installed {name}" can't swallow the notes after it. What
// Windows adds to its own ("Access is denied. (os error 5)") belongs to that sentence
const END = "[.!?] (?!\\(os error )";
const PART = `((?:(?!${END}).)+?)`;
const shape = (key: string) => `^${key.split(/(\{\w+\})/).map((part) => (/^\{\w+\}$/.test(part) ? PART : part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))).join("")}$`;
let patterns: { all: Pattern[]; outer: Pattern[] } | null = null;
/** How much of a pattern is its own words. The one with the most is tried first, so "Copying gachamod ({done} of
 *  {total} MB)" never loses to "Copying {name}", wherever the two are in the list. */
const ownWords = (key: string) => key.replace(/\{\w+\}/g, "").length;
/** The patterns, and of those the ones with another message in them: first the ones with a fixed beginning. */
function compiled() {
  if (patterns) return patterns;
  const all = [...BACKEND].sort((a, b) => ownWords(b) - ownWords(a)).map((key): Pattern => {
    const names = [...key.matchAll(/\{(\w+)\}/g)].map((m) => m[1]!);
    const p: Pattern = { key, names, re: new RegExp(shape(key), "s") };
    const inner = names.find((n) => MESSAGE.test(n));
    const [before = "", tail = "{"] = inner ? key.split(`{${inner}}`) : [];
    if (tail.includes("{")) return p;
    const at = before.lastIndexOf("}") + 1;
    return { ...p, around: { head: new RegExp(shape(before.slice(0, at)), "s"), gap: before.slice(at), tail } };
  });
  const outer = all.filter((p) => p.around);
  return patterns = { all, outer: [...outer.filter((p) => !p.key.startsWith("{")), ...outer.filter((p) => p.key.startsWith("{"))] };
}

/** A list the backend wrote, joined the way this language joins one. Two names joined by a bare "and" can also be one
 *  name ("Black and White"), so those only count where that can't be. */
function listed(name: string, text: string): string | undefined {
  const cut = text.lastIndexOf(", and ");
  const two = NO_AND.test(name) ? text.split(" and ") : [];
  const items = cut > 0 ? [...text.slice(0, cut).split(", "), text.slice(cut + 6)] : two.length === 2 ? two : null;
  if (!items) return undefined;
  const more = /^(\d+) more$/.exec(items[items.length - 1]);
  if (more) items.splice(-1, 1, tn(Number(more[1]), "{n} more", "{n} more"));
  return new Intl.ListFormat(lang, { type: "conjunction" }).format(items);
}

/** A pattern's translation with what each placeholder holds, in the user's language where that isn't a name. */
function put(p: Pattern, held: string[]): string | undefined {
  const tr = lookup(p.key);
  return tr && fill(tr, Object.fromEntries(p.names.map((name, i) => {
    const text = held[i]!;
    return [name, (OURS.test(name) || NAMELESS.has(text) ? lookup(text) : LIST.test(name) ? listed(name, text) : undefined) ?? text];
  })));
}

/** `text` as `p` with a message gachamod knows in it, which can be several sentences: "Couldn't move Bunny: The drive is
 *  full. Free some space, then try again". A name can have the words in it that come before the message ("Re: Zero"), so
 *  each place they are at counts. */
function carrying(p: Pattern, text: string): string | undefined {
  const { head, gap, tail } = p.around!, end = text.length - tail.length;
  if (!text.endsWith(tail)) return undefined;
  for (let i = text.indexOf(gap); i >= 0 && i + gap.length < end; i = text.indexOf(gap, i + 1)) {
    const m = head.exec(text.slice(0, i));
    const said = m ? whole(text.slice(i + gap.length, end)) : undefined;
    if (said !== undefined) return put(p, [...m!.slice(1), said]);
  }
  return undefined;
}

/** One sentence or a whole message, if a catalog line or pattern covers it. `stopped`: a full stop at its end is no part of a name
 *  there ("Updated Ellen Joe."). */
function backendOne(text: string, stopped = false): string | undefined {
  const exact = lookup(text);
  if (exact) return exact;
  const { all, outer } = compiled();
  // a message with another one in it goes first. The one inside fits a pattern too, and one that starts with a name
  // would take everything before it for the name ("Couldn't change Bunny: Bunny")
  for (const p of outer) {
    const said = carrying(p, text);
    if (said !== undefined) return said;
  }
  for (const p of all) {
    const m = stopped && p.key.endsWith("}") ? null : p.re.exec(text);
    if (m) return put(p, m.slice(1));
  }
  // what Windows said, or a path, in brackets after a message that stands without it (error.rs Detailed)
  for (let i = text.endsWith(")") ? text.indexOf(" (") : -1; i > 0; i = text.indexOf(" (", i + 1)) {
    const said = whole(text.slice(0, i)), raw = text.slice(i + 2, -1);
    if (said !== undefined) return `${said} (${whole(raw) ?? raw})`;
  }
  return undefined;
}
/** The same for a message that may keep its full stop, which its pattern may not have. */
function whole(text: string): string | undefined {
  const hit = backendOne(text, text.endsWith("."));
  if (hit !== undefined || !text.endsWith(".")) return hit;
  const bare = backendOne(text.slice(0, -1));
  return bare === undefined ? undefined : /[.!?。！？]$/.test(bare) ? bare : bare + (fullStop ? "。" : ".");
}

/** A message from the backend (an error, a toast it sent) in the user's language. Unknown text stays English. */
export function tb(text: string): string {
  if (lang === "en" || !text) return text;
  let out = whole(text);
  if (out === undefined) {
    // several sentences joined: translate the ones we know
    const sentences = text.split(/(?<=[.!?])\s+(?!\(os error )/);
    if (sentences.length > 1) {
      // take the longest run of sentences a pattern knows, so a two-sentence message joined to another still matches
      const done: string[] = [];
      let known = false;
      for (let i = 0; i < sentences.length;) {
        let j = sentences.length;
        let hit: string | undefined;
        for (; j > i; j--) if ((hit = whole(sentences.slice(i, j).join(" "))) !== undefined) break;
        if (hit !== undefined) { done.push(hit); known = true; i = j; } else { done.push(sentences[i]); i++; }
      }
      if (known) out = done.join(sentenceGap);
    }
  }
  if (out === undefined) return text;
  remember(out, text);
  return out;
}
