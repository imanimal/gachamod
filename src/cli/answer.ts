// What every command of the command line has at hand: the words typed, a way to say how far it is, and the errors it answers
// with. Texts for the terminal are English whatever language the window has, like the program's own help. Owner: SYSTEM area.
import { errorEnglish } from "../lib/api";
import { english } from "../lib/i18n";
import { onToastShown } from "../ui/toast";

export interface Answer { text: string; data: unknown }

/** It isn't done, and why. "ask": a yes or a choice is needed first, and nothing was changed. "several": a name fits more
 *  than one. The rest are for programs to tell apart. */
export type Why = "ask" | "several" | "not_found" | "not_set_up" | "failed" | "arguments" | "stopped";
export class No extends Error {
  constructor(text: string, readonly why: Why = "failed", readonly data: unknown = null) { super(text); }
}

export interface Ctx {
  args: string[];
  /** An option without a value was typed. */
  has: (name: string) => boolean;
  /** An option's value. */
  opt: (name: string) => string | undefined;
  /** What `call` hands on. */
  with: Record<string, unknown>;
  note: (text: string) => void;
  /** Nobody waits any more. */
  gone: AbortSignal;
}

export const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
export const lines = (...l: Array<string | false | null | undefined>) => l.filter((x): x is string => typeof x === "string" && x !== "").join("\n");
/** Rows with their columns under each other. The last column is never padded. */
export function table(rows: string[][]): string {
  const wide = rows[0]?.map((_, i) => Math.max(...rows.map((r) => (r[i] ?? "").length))) ?? [];
  return rows.map((r) => r.map((c, i) => (i < r.length - 1 ? c.padEnd(wide[i]!) : c)).join("  ").trimEnd()).join("\n");
}
export const size = (bytes: number) => (bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : bytes >= 1e6 ? `${Math.round(bytes / 1e6)} MB` : `${Math.max(1, Math.round(bytes / 1e3))} KB`);
export const day = (seconds: number) => (seconds > 0 ? new Date(seconds * 1000).toISOString().slice(0, 10) : "unknown");

/** An error in English: the backend's own words, or what the window would show. */
export const errorWords = (e: unknown) => english(e instanceof Error ? e.message : errorEnglish(e));

/** Run something of the app's that says how it went in toasts. What it said, in English, and what went wrong. */
export async function heard<T>(job: () => Promise<T>): Promise<{ result: T; said: string[]; bad: string[] }> {
  const said: string[] = [], bad: string[] = [];
  const off = onToastShown((_, en, wrong) => (wrong ? bad : said).push(en));
  try { return { result: await job(), said, bad }; } finally { off(); }
}

let last: Promise<unknown> = Promise.resolve();
/** One change after the other: two commands at once would each read the mods in the middle of the other's work, and hear the
 *  other's toasts. What only waits (a download) stays out of it. */
export function inTurn<T>(job: () => Promise<T>): Promise<T> {
  const p = last.then(job);
  last = p.catch(() => {});
  return p;
}
