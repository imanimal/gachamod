// What the player wants from the menu over the game, and the one runner that brings it there. A click counts at once: the
// tile shows it, and it stays so whatever an older click's answer says. One that comes before the last one went out takes
// its place, so of ten quick clicks the first and the last are sent. A character's skins never wait for another's.
// The tiles read `wanted`; the calls are the wishes' own (`send`). Owner: INGAME area.

export interface Wish {
  /** Whose it is: a character, or the game's profiles. */
  lane: string;
  /** The control that was pressed: it carries the ring. */
  at: string;
  /** The slot a character's group is to show, */
  slot?: number;
  /** or the mod to turn on or off beside that, and whether it takes the place of what changes the same parts. */
  mod?: string; on?: boolean; alone?: boolean;
  /** It may go out while an older one of its kind is under way: the backend drops what is left of that one. */
  swift?: boolean;
  /** Do it. Done once the screen has the new state, an error when it was refused. `counts`: nothing newer took its place;
   *  `last`: nothing else is wanted meanwhile. */
  send: (is: { counts: () => boolean; last: () => boolean }) => Promise<void>;
}

/** Whether two mods of a character change the same parts, so only one of them can show. */
export type Clash = (a: string, b: string) => boolean;

/** `newer` makes `older` pointless: another skin of the same group, another profile, the same mod again, or a mod that takes
 *  the place of one that is only just going on. */
export function overtakes(newer: Wish, older: Wish, clash: Clash): boolean {
  if (newer.lane !== older.lane) return false;
  if (newer.mod === undefined) return older.mod === undefined;
  if (newer.mod === older.mod) return true;
  return !!newer.on && !!newer.alone && !!older.on && older.mod !== undefined && clash(newer.mod, older.mod);
}

/** After a click, newer ones have this long to take its place (the first of a row goes out at once), and a wait shorter than
 *  this has no ring. */
export const SETTLE_MS = 150, RING_MS = 150;

type Timer = ReturnType<typeof setTimeout>;
interface Clock { now: () => number; set: (f: () => void, ms: number) => Timer; clear: (t: Timer | undefined) => void }
const real: Clock = { now: () => performance.now(), set: (f, ms) => setTimeout(f, ms), clear: (t) => clearTimeout(t) };

export class Wishes {
  /** Oldest first. `out`: it was sent. `old`: a newer one took its place meanwhile, and what comes of it counts for nothing. */
  private list: Array<{ wish: Wish; out: boolean; old: boolean }> = [];
  private asked = new Map<string, number>();
  private timers = new Map<string, Timer>();
  private subs = new Set<() => void>();
  /** Goes up with every change, for useSyncExternalStore. */
  version = 0;
  /** Nothing of a lane is under way any more. `ok`: how its last one ended. */
  onIdle: (lane: string, last: Wish, ok: boolean) => void = () => {};
  clash: Clash = () => true;

  constructor(private clock: Clock = real) {}

  subscribe = (f: () => void) => { this.subs.add(f); return () => { this.subs.delete(f); }; };
  private changed() { this.version++; this.subs.forEach((f) => f()); }

  /** The wishes that count, oldest first. */
  of(lane?: string): Wish[] {
    return this.list.filter((w) => !w.old && (lane === undefined || w.wish.lane === lane)).map((w) => w.wish);
  }
  /** The last thing asked for, while it isn't there yet. */
  newest(): Wish | null { return this.of().at(-1) ?? null; }
  get any() { return this.list.some((w) => !w.old); }

  ask(wish: Wish) {
    const quiet = !this.list.some((w) => w.wish.lane === wish.lane) && this.clock.now() - (this.asked.get(wish.lane) ?? -Infinity) >= SETTLE_MS;
    this.asked.set(wish.lane, this.clock.now());
    for (const w of this.list) w.old ||= overtakes(wish, w.wish, this.clash);
    this.list = this.list.filter((w) => w.out || !w.old);
    this.list.push({ wish, out: false, old: false });
    if (quiet) this.go(wish.lane, true); else this.soon(wish.lane);
    this.changed();
  }

  /** `p`, or null as soon as something else is wanted: what a click waits for never holds up the next one. */
  unless<T>(is: { last: () => boolean }, p: Promise<T>): Promise<T | null> {
    return new Promise((done, failed) => {
      const off = this.subscribe(() => { if (!is.last()) end(null); });
      const end = (v: T | null) => { off(); done(v); };
      if (!is.last()) end(null);
      p.then(end, (e) => { off(); failed(e); });
    });
  }

  /** Send what waits for more clicks now: the menu closes. */
  hurry() { for (const lane of [...this.timers.keys()]) this.go(lane, true); }

  private soon(lane: string) {
    this.clock.clear(this.timers.get(lane));
    const left = SETTLE_MS - (this.clock.now() - (this.asked.get(lane) ?? -Infinity));
    this.timers.set(lane, this.clock.set(() => this.go(lane, true), Math.max(0, left)));
  }

  /** Send the lane's next wish, when it may go. */
  private go(lane: string, settled: boolean) {
    if (settled) { this.clock.clear(this.timers.get(lane)); this.timers.delete(lane); }
    const mine = this.list.filter((w) => w.wish.lane === lane), next = mine.find((w) => !w.out);
    // (still settling: its timer comes back here)
    if (!next || this.timers.has(lane)) return;
    if (mine.some((w) => w.out && !(next.wish.swift && w.wish.swift))) return;
    next.out = true;
    const { wish } = next;
    const over = (ok: boolean) => {
      this.list = this.list.filter((w) => w !== next);
      if (!next.old && !this.of(lane).length) this.onIdle(lane, wish, ok);
      this.changed();
      this.go(lane, false);
    };
    wish.send({ counts: () => !next.old, last: () => !next.old && this.of().length === 1 }).then(() => over(true), () => over(false));
  }
}

/** What a character shows with these wishes on top of what the backend says. `way`: the mods that aren't in yet. */
export function wanted(base: { slot: number; on: ReadonlySet<string> }, wishes: Wish[], modAt: (slot: number) => string | undefined, clash: Clash): { slot: number; on: Set<string>; way: Set<string> } {
  let slot = base.slot;
  const on = new Set(base.on), way = new Set<string>();
  const takesPlace = (mod: string) => { for (const o of [...on]) if (o !== mod && clash(mod, o)) { on.delete(o); way.delete(o); } };
  for (const w of wishes) {
    if (w.mod === undefined) {
      way.delete(modAt(slot) ?? "");
      slot = w.slot ?? 0;
      const mod = modAt(slot);
      if (mod) { way.add(mod); takesPlace(mod); }
    } else if (!w.on) { on.delete(w.mod); way.delete(w.mod); } else {
      const shown = modAt(slot);
      if (w.alone) { takesPlace(w.mod); if (shown && clash(w.mod, shown)) { slot = 0; way.delete(shown); } }
      on.add(w.mod);
      way.add(w.mod);
    }
  }
  return { slot, on, way };
}
