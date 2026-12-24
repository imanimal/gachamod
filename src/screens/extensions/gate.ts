// What stands between an extension's page and the library: which calls change something, what each needs, and how often.
// The page says nothing about itself that counts: whether it was clicked, whether it's on screen and which package it
// belongs to come from its frame (ExtensionFrame.tsx), its permissions from the installed list. Rust checks the
// permission, the game, the ids and the pace again (gacha-core extensions/manage.rs). Owner: EXTENSIONS area.
import type { ExtAbility, InstalledExt } from "../../lib/api";

/** The calls that change something, and the ability each needs. */
export const CHANGES: Record<string, ExtAbility> = { setMods: "mods", setOption: "options", setOptions: "options", useProfile: "profiles", saveProfile: "profiles", install: "install" };
/** Mods one call can turn on or off. */
export const MAX_MODS = 50;
/** Changes an extension can make in a second. */
export const PER_SECOND = 4;

/** What a call says when the player took its permission away, as the backend does. */
export const takenAway = (name: string) => `You took away the permission ${name} needs for this. The extension's menu in Extensions gives it back`;

/** Throws unless the package asks for an ability and still has it. */
export function mayUse(ext: InstalledExt, ability: ExtAbility) {
  const m = ext.manifest;
  if (!m || !ext.enabled) throw new Error("That extension is turned off");
  if (!m.permissions.manage.includes(ability)) throw new Error(`${m.name} doesn't ask for "${ability}" in permissions.manage`);
  if (ext.taken.includes(`manage:${ability}`)) throw new Error(takenAway(m.name));
}

/** How a call came: right after a click or a key press in the page, and from a page that can be seen. */
export interface How { pressed: boolean; onScreen: boolean }

/** One extension's pace. */
export class Pace {
  private lately: number[] = [];
  take(now: number) {
    this.lately = this.lately.filter((t) => now - t < 1000);
    if (this.lately.length >= PER_SECOND) throw new Error("Too many changes at once. Wait a second, then try again");
    this.lately.push(now);
  }
}
const paces = new Map<string, Pace>();
export function paceOf(id: string): Pace {
  let p = paces.get(id);
  if (!p) { p = new Pace(); paces.set(id, p); }
  return p;
}

/** The checks before a call that changes something. */
export function mayChange(ext: InstalledExt, method: string, how: How, pace: Pace, now: number) {
  mayUse(ext, CHANGES[method]!);
  if (!how.onScreen) throw new Error("Only a page on screen can change something");
  if (!how.pressed) throw new Error(`${method}() works only right after someone clicks or presses a key in the page`);
  pace.take(now);
}

/** The ids a call names, once each. */
export function idsOf(raw: unknown): string[] {
  const list = Array.isArray(raw) ? raw : [raw];
  if (!list.every((x): x is string => typeof x === "string" && x.length > 0)) throw new Error("setMods takes a list of mod ids, like the id of each mod from gachamod.mods()");
  const ids = [...new Set(list)];
  if (!ids.length) throw new Error("Name at least one mod");
  if (ids.length > MAX_MODS) throw new Error(`${MAX_MODS} mods at a time is the most`);
  return ids;
}

/** A whole number above zero, from a number or its digits. */
export function idNumber(raw: unknown, what: string): number {
  const n = typeof raw === "string" && /^\d{1,12}$/.test(raw) ? Number(raw) : raw;
  if (typeof n !== "number" || !Number.isSafeInteger(n) || n <= 0) throw new Error(`${what} must be a number, like 123456`);
  return n;
}

/** Calls of one page, a few at a time in the order they came. A page that floods gachamod is refused past `most` waiting
 *  calls or `perSecond` in all, which is far more than a page needs. */
export class Line {
  private running = 0;
  private waiting: Array<() => void> = [];
  private since = 0;
  private count = 0;
  constructor(private readonly atOnce = 6, private readonly most = 200, private readonly perSecond = 300) {}
  async run<T>(job: () => Promise<T>, now = Date.now()): Promise<T> {
    if (now - this.since >= 1000) { this.since = now; this.count = 0; }
    if (++this.count > this.perSecond || (this.running >= this.atOnce && this.waiting.length >= this.most)) {
      throw new Error("Too many calls at once. Wait for the answers before asking for more");
    }
    if (this.running >= this.atOnce) await new Promise<void>((go) => this.waiting.push(go));
    this.running++;
    try { return await job(); } finally { this.running--; this.waiting.shift()?.(); }
  }
}
