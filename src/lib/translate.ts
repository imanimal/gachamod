// What people wrote on GameBanana in a language the player doesn't read, in theirs: a mod's page, its toggles, its files,
// names on cards, comments. Firefox's translator does it on this PC (translate.worker.ts): no text leaves it. A language's
// files (15 to 40 MB) are loaded from Mozilla once, when a page needs them (gacha-core translate.rs). Owner: BROWSE area.
import { createContext, useContext, useEffect, useMemo, useState, useSyncExternalStore } from "react";
import { translateFiles } from "./api";
import { lang } from "./i18n";
import { pref } from "./prefs";
import { inTauri } from "./tauri";
import { languageOf, latinOf, sizeOf } from "./languageOf";
import type { Answer, Ask, LanguageFiles } from "./translate.worker";

/** This window can translate. The browser demo has no language files. */
export const canTranslate = () => inTauri();

/** "Translate mod pages" (Settings, GameBanana): on unless turned off. */
export const translatePref = pref<boolean>("browse.translate", true, (r) => r !== "0", (v) => (v ? "1" : "0"));
/** English pages too, for a player whose gachamod isn't in English: many read it, so it waits for a press on the page. */
export const translateEnglishPref = pref<boolean>("browse.translateEnglish", false, (r) => r === "1", (v) => (v ? "1" : "0"));

/** The player's language as Mozilla names it. */
export const HOME = ({ "zh-CN": "zh-Hans", "zh-TW": "zh-Hant", "pt-BR": "pt" } as Record<string, string>)[lang] ?? lang;
const base = (l: string) => l.split("-")[0]!;
const words = new Intl.DisplayNames([lang], { type: "language" });
/** "Chinese", in the player's language. */
export const languageName = (l: string) => { try { return words.of(base(l)) ?? l; } catch { return l; } };

/** Whether a text in this language is shown in the player's. */
const foreign = (l: string | null, english: boolean): l is string => !!l && l !== "latin" && base(l) !== base(HOME) && (l !== "en" || english);

// ── the translator ──

/** What the page's line says: a language's files on their way (0 to 1), ones that couldn't be loaded, one Mozilla has none for, or ready. */
export type State = { at: "loading"; part: number } | { at: "failed"; again: () => void } | { at: "none" } | { at: "ready" };
const states = new Map<string, State>(), subs = new Set<() => void>();
const say = (from: string, s: State) => { states.set(from, s); subs.forEach((f) => f()); };
const sub = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
export const useLanguageState = (from: string | null) => useSyncExternalStore(sub, () => (from ? states.get(from) : undefined));
/** Moves when a language that failed may be asked again, so its texts are. */
let round = 0;
const useRound = () => useSyncExternalStore(sub, () => round);

/** From one language to the player's: straight, or by way of English. */
const way = (from: string) => (from === "en" || HOME === "en" ? [`${from}>${HOME}`] : [`${from}>en`, `en>${HOME}`]);

let worker: Worker | null = null, asked = 0, rest = 0;
const waiting = new Map<number, { done: (a: Answer) => void }>();
/** It holds close to 400 MB: gone after a quiet minute, and back in half a second. */
const REST_MS = 60_000;
type Task = Ask extends infer A ? (A extends { id: number } ? Omit<A, "id"> : never) : never;
function ask(m: Task, move: Transferable[] = []): Promise<Answer> {
  window.clearTimeout(rest);
  if (!worker) {
    worker = new Worker(new URL("./translate.worker.ts", import.meta.url), { type: "module" });
    worker.onmessage = (e: MessageEvent<Answer>) => { waiting.get(e.data.id)?.done(e.data); waiting.delete(e.data.id); };
    worker.onerror = (e) => { for (const [id, w] of waiting) w.done({ id, error: e.message || "The translator stopped" }); waiting.clear(); stop(); };
  }
  const id = ++asked;
  return new Promise<Answer>((done) => { waiting.set(id, { done }); worker!.postMessage({ ...m, id }, move); })
    .finally(() => { if (!waiting.size) rest = window.setTimeout(stop, REST_MS); });
}
function stop() { worker?.terminate(); worker = null; loaded.clear(); }

const loaded = new Map<string, Promise<void>>();
let listening = false;
const parts = new Map<string, number>();
/** A pair's files, into the translator. */
function load(pair: string): Promise<void> {
  const hit = loaded.get(pair);
  if (hit) return hit;
  const [from, to] = pair.split(">") as [string, string];
  const make = (async () => {
    const list = await translateFiles.get(from, to);
    const files: LanguageFiles[] = await Promise.all(list.map(async (f) => ({ ...f, data: await translateFiles.file(from, to, f.kind) })));
    const a = await ask({ load: pair, files }, files.map((f) => f.data));
    if (a.error) throw new Error(a.error);
  })();
  loaded.set(pair, make);
  make.catch(() => { if (loaded.get(pair) === make) loaded.delete(pair); });
  return make;
}

const ready = new Map<string, Promise<boolean>>();
/** Everything for a language is here. */
function prepare(from: string): Promise<boolean> {
  const pairs = way(from), hit = ready.get(from);
  // the translator went to rest since: its files are on the disk
  if (hit && pairs.every((p) => loaded.has(p))) return hit;
  if (!listening) {
    listening = true;
    void translateFiles.onProgress(({ from: a, to: b, part }) => {
      parts.set(`${a}>${b}`, part);
      for (const [l, s] of states) if (s.at === "loading" && way(l).includes(`${a}>${b}`)) say(l, { at: "loading", part: way(l).reduce((n, p) => n + (parts.get(p) ?? 0), 0) / way(l).length });
    });
  }
  if (states.get(from)?.at !== "ready") say(from, { at: "loading", part: 0 });
  const make = Promise.all(pairs.map(load)).then(() => { say(from, { at: "ready" }); return true; }, (e: unknown) => {
    const none = /has no files to translate/.test(String((e as { message?: string })?.message ?? e));
    say(from, none ? { at: "none" } : { at: "failed", again: () => { ready.delete(from); round++; void prepare(from); } });
    return false;
  });
  ready.set(from, make);
  return make;
}

const done = new Map<string, string>();
const MOST = 6000;
/** Short texts (toggles, names) are kept, for the next start and for the menu over the game, whose window is another one: it
 *  shows them without starting the translator beside a running game. */
const KEPT = `gm.tr.${HOME}`, SHORT = 140, KEEP = 600;
const readKept = () => { try { for (const [k, v] of JSON.parse(localStorage.getItem(KEPT) ?? "[]") as Array<[string, string]>) if (!done.has(k)) done.set(k, v); } catch { /* storage off, or not ours */ } };
let keeping = 0, read = false;
function keep() {
  window.clearTimeout(keeping);
  keeping = window.setTimeout(() => {
    readKept();
    try { localStorage.setItem(KEPT, JSON.stringify([...done].filter(([k, v]) => k.length + v.length < 2 * SHORT).slice(-KEEP))); } catch { /* storage off or full */ }
  }, 1500);
}
/** Texts of one language in the player's, null for each that can't be. The room around them stays. */
async function put(texts: string[], from: string): Promise<Array<string | null>> {
  if (!read) { read = true; readKept(); }
  const key = (x: string) => `${from}\n${x}`, todo = [...new Set(texts.filter((x) => x.trim() && !done.has(key(x))))];
  if (todo.length && await prepare(from)) {
    const a = await ask({ by: way(from), texts: todo.map((x) => plainer(x.trim(), from)) });
    a.texts?.forEach((is, i) => {
      const x = todo[i]!, inner = x.trim(), at = x.indexOf(inner);
      if (done.size >= MOST) done.delete(done.keys().next().value!);
      if (is.trim()) done.set(key(x), x.slice(0, at) + tidy(inner, is.trim()) + x.slice(at + inner.length));
    });
    if (a.texts) keep();
  }
  return texts.map((x) => done.get(key(x)) ?? null);
}

// ── words of modding ──

/** What players write in Chinese that the translator takes for something else, in plainer Chinese it knows. Each was tried. */
const PLAINER: Array<[RegExp, string]> = [[/[去反]虚化/g, "去除淡出效果"], [/虚化/g, "淡出"], [/封号/g, "被封禁账号"], [/自由视角/g, "自由摄像机"], [/锁定视角/g, "锁定摄像机"], [/^开关(?=\S)/g, "打开或关闭"],
  [/默认是?开[启着的]*/g, "默认已启用"], [/默认是?关[闭着的]*/g, "默认已禁用"], [/反作弊(?!系统)/g, "反作弊系统"], [/键位/g, "按键"], [/贴图/g, "纹理"], [/黑丝/g, "黑色丝袜"], [/白丝/g, "白色丝袜"], [/立绘/g, "角色插图"], [/后果自负/g, "风险由您自己承担"]];
export const plainer = (x: string, from: string) => (from === "zh-Hans" ? PLAINER.reduce((y, [a, b]) => y.replace(a, b), x) : x);
/** A label stays one: no full stop where the author has none. And a mod isn't a "module". */
export function tidy(of: string, is: string): string {
  const s = /[.。!！?？…:：;；,，]$/.test(of) ? is : is.replace(/(?<!\.)\.$/, "");
  return HOME === "en" && /模组|모드|MOD/i.test(of) ? s.replace(/\bmodule(s?)\b/g, "mod$1").replace(/\bModule(s?)\b/g, "Mod$1") : s;
}

// ── for the screens ──

/** What a page says about its texts: `show`: the player wants them translated here; `latin`: the language of its texts in Latin letters
 *  (null: the player's own, or not known); `japanese`: characters without kana are Japanese on it. */
export interface PageLanguage { show: boolean; latin: string | null; japanese: boolean }
export const TranslateContext = createContext<PageLanguage>({ show: true, latin: null, japanese: false });

function useOn(): PageLanguage & { on: boolean; english: boolean } {
  const page = useContext(TranslateContext), on = translatePref.use(), english = translateEnglishPref.use();
  return { ...page, on: on && page.show && canTranslate(), english };
}
const langOf = (text: string, page: PageLanguage) => { const l = languageOf(text, page.japanese); return l === "latin" ? page.latin : l; };

/** A text as the player reads it: as written at first and where nothing is to do, translated once that's there. */
export function useTranslated(text: string): string;
export function useTranslated(text: string | null | undefined): string | null | undefined;
export function useTranslated(text: string | null | undefined): string | null | undefined {
  const page = useOn(), again = useRound(), from = text && page.on ? langOf(text, page) : null, does = foreign(from, page.english) ? from : null;
  const [got, setGot] = useState<{ of: string; is: string } | null>(null);
  useEffect(() => {
    if (!does || !text) return;
    let live = true;
    void put([text], does).then(([is]) => { if (live && is) setGot({ of: text, is }); });
    return () => { live = false; };
  }, [text, does, again]);
  return does && got && got.of === text ? got.is : text;
}

/** The same for HTML that is already cleaned: its words change, everything else in it stays. */
export function useTranslatedHtml(html: string): string {
  const page = useOn(), again = useRound(), { on, latin, japanese, english } = page;
  const [got, setGot] = useState<{ of: string; is: string } | null>(null);
  useEffect(() => {
    if (!on || !html) return;
    const box = document.createElement("template");
    box.innerHTML = html;
    const todo: Array<[Text, string]> = [], walk = document.createTreeWalker(box.content, NodeFilter.SHOW_TEXT);
    for (let n = walk.nextNode(); n; n = walk.nextNode()) {
      const x = n as Text, from = langOf(x.data, { show: true, latin, japanese });
      if (foreign(from, english) && !x.parentElement?.closest("code, pre, kbd") && !/^\s*https?:\/\/\S+\s*$/.test(x.data)) todo.push([x, from]);
    }
    if (!todo.length) return;
    let live = true;
    void (async () => {
      // a few at a time, so a long page fills from the top
      for (let i = 0; i < todo.length; i += 8) {
        const some = todo.slice(i, i + 8);
        for (const from of new Set(some.map(([, l]) => l))) {
          const mine = some.filter(([, l]) => l === from), is = await put(mine.map(([x]) => x.data), from);
          mine.forEach(([x], n) => { if (is[n]) x.data = is[n]!; });
        }
        if (!live) return;
        setGot({ of: html, is: box.innerHTML });
      }
    })();
    return () => { live = false; };
  }, [html, on, latin, japanese, english, again]);
  return on && got?.of === html ? got.is : html;
}

/** What language a page's texts are in, for its line and its context: the foreign one with the most in it, and what its Latin
 *  letters are. `both`: the author wrote it in one the player reads too, so nothing needs translating by itself. */
export function usePageLanguage(texts: string[]): { from: string | null; latin: string | null; japanese: boolean; both: boolean } {
  const all = texts.filter(Boolean).join("\n"), english = translateEnglishPref.use();
  return useMemo(() => pageLanguage(all, english), [all, english]);
}
export function pageLanguage(all: string, english: boolean): { from: string | null; latin: string | null; japanese: boolean; both: boolean } {
  const japanese = languageOf(all) === "ja", lines = all.split("\n").map((l) => [l, languageOf(l, japanese)] as const);
  const latin = latinOf(lines.filter(([, l]) => l === "latin").map(([l]) => l).join("\n"));
  const much = new Map<string, number>();
  for (const [l, of] of lines) { const is = of === "latin" ? latin : of; if (is) much.set(is, (much.get(is) ?? 0) + sizeOf(l)); }
  const [from, most] = [...much].filter(([l]) => foreign(l, true)).sort((a, b) => b[1] - a[1] || Number(a[0] === "en"))[0] ?? [null, 0];
  const reads = [...much].filter(([l]) => !foreign(l, english)).reduce((n, [, x]) => n + x, 0);
  return { from, latin: latin && base(latin) !== base(HOME) ? latin : null, japanese, both: !!from && foreign(from, english) && reads >= most * 0.4 };
}
