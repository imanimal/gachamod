// Every click, key and drop answers, from this one place. What a press starts (a backend call, a web request, anything
// given to activity.ts `track`) is tied to it here, across awaits, and while that runs the control that was pressed says
// so, everywhere the same way:
//   at once   a pressed look (kit.css: :active, and [data-press] for a key or the controller)
//   0.1 s     the control greys out and carries the loading ring (ui/ring.ts), filling as the work says how far it is
//   1 s       words for what it's doing, in a pill where the messages show (ui/toast.tsx) that turns into the result
//   the end   the ring closes into a tick for a moment where the control looks as it did before, so the tick is the only sign
//             (Rescan, Back up). Where the control shows the result itself (Following turned into Follow, a switch) or
//             something was taken away, the ring just goes: a tick there reads as the opposite. A failure says why
// A press with nothing left to mark (a menu item, a window that closed, a shortcut, the controller, a drop) gets the pill
// from 0.1 s on. Pressing the same thing again meanwhile only pulses its ring: it never starts twice, and never says
// nothing. Nobody has to ask for any of this: a handler that calls the backend or the web has it.
//
// How work finds its press. The input event gives its press the turn (`now`) until the browser's next task, which covers
// the handler, what it awaits that is ready, and what React draws for it. When tied work answers, its press has the turn
// again for what the job does next, and so it has after a short timer, a frame or a platform promise the job waited for
// (`carry`). Work started in nobody's turn (a page loading by itself, a timer, a check in the background) marks nothing.
// Neither does what a page or window that a press opened loads for itself (`opened`): that shows its own wait.
// Owner: SHELL area.
import { drawRing, flashPress, pulseRing, ringSaysBusy, type Ring } from "../ui/ring";
import { english } from "./i18n";
import { progressOf, stepsOf } from "./progress";

/** Work shorter than this shows nothing. */
export const RING_MS = 100;
/** Past this, the pill says what it's doing. */
export const WORDS_MS = 1000;
/** A timer or frame this short is the job catching its breath, not a new one. */
const CARRY_MS = 400;
/** How often a wait that shows is looked at: its progress, and whether its control is still there. */
const LOOK_MS = 100;
/** How long a control has to show its new state before the ring decides on its tick. */
const REDRAW_MS = 90;
/** Controls that show a state of their own, or that take something away. */
const STATEFUL = "label.toggle, label.check, .select, [aria-pressed], [aria-checked], [aria-selected], .btn-danger, .danger";
/** How long the pill of a job without a message of its own shows its tick. */
const DONE_MS = 900;

export interface Work {
  /** What it does, as a short sentence: "Reading the Mods folder". Left out for work nobody named. */
  what?: string;
  /** What can hold it up. */
  hold?: string;
  /** The backend command, whose progress (lib/progress.ts) fills the ring. */
  cmd?: string;
}
interface Running extends Work { since: number }
/** Work that turns something on or off, or takes it away: what's on screen shows it, and a tick would say "added". */
const NO_TICK = /set_enabled|set_part|set_var|remove|delete|trash|discard|clear|cancel|stop|undo|dismiss|hide|block|unfollow|forget|purge|reset|disable/;

/** Starting and closing a game. */
const PLAYS = /^game_(launch|cancel|close|stop)$/;

/** One press and the work it started. */
export interface Job {
  readonly id: number;
  /** The control that was pressed; null for a shortcut, the controller, a drop, or a place that isn't a control. */
  readonly el: HTMLElement | null;
  /** What carries the ring: that control, or the thing it acted for (`actsFor`). */
  on: HTMLElement | null;
  /** The pill comes with the ring, not after a second: the thing that was pressed is gone. */
  soon: boolean;
  /** Its name and state then, to notice when it has become another one (Ask that turned into Stop). */
  readonly said: string;
  /** The keys, when it was a shortcut, and what had the focus. */
  readonly keys: string;
  readonly target: EventTarget | null;
  /** Where the pointer was, in the window. */
  readonly x: number | null;
  readonly y: number | null;
  readonly at: number;
  works: Running[];
  /** Short timers and frames of its own that it waits for. */
  held: number;
  /** Its work turned something off or took it away (NO_TICK). */
  quiet: boolean;
  frames: number;
  /** When it last had nothing running. */
  idle: number;
  over: boolean;
  shown: boolean;
  /** How its last work ended: undefined when that was called off. */
  ok: boolean | undefined;
  error: unknown;
  /** A message or window said how it went (or that it failed). */
  told: boolean;
  /** How many waits with words were on screen when it began: one more now is its own. */
  waits: number;
  ring: Ring | null;
  pill: Pill | null;
  timer: ReturnType<typeof setTimeout> | undefined;
  ends: Array<(ok: boolean) => void>;
}

/** What the pill of a job says (ui/toast.tsx draws it). */
export interface Pill {
  readonly id: number;
  what: string;
  hold: string;
  since: number;
  /** 0..1, null while the work hasn't said. */
  progress: number | null;
  /** "12 of 24", when the work counts things. */
  steps: { done: number; total: number } | null;
  state: "works" | "done";
  /** Goes up when the thing is pressed again. */
  pulses: number;
}

let seq = 0;
/** Whose turn it is. */
let now: Job | null = null;
let turn = 0;
/** What starts now belongs to nobody, whoever's turn it is. */
let mute = false;
const working = new Set<Job>();
const byControl = new Map<Element, Job>();
const showing = new Set<Job>();

// the browser's own, from before `carry` wraps them
const later = (f: () => void, ms: number) => setTimeoutRaw(f, ms);
let setTimeoutRaw: (f: () => void, ms: number) => ReturnType<typeof setTimeout> = (f, ms) => setTimeout(f, ms);
type Tasks = { scheduler?: { postTask?: (f: () => void, o: { priority: string }) => Promise<unknown> } };
/** Run `f` in the browser's next task, ahead of timers and messages. */
function nextTask(f: () => void) {
  const post = (globalThis as Tasks).scheduler?.postTask;
  if (post) void post.call((globalThis as Tasks).scheduler, f, { priority: "user-blocking" }); else later(f, 0);
}

/** Give `job` the turn until the browser's next task. */
function enter(job: Job | null) {
  now = job;
  const mine = ++turn;
  if (job) nextTask(() => { if (turn === mine) now = null; });
}

const waitsNow = () => (typeof document === "undefined" ? 0 : document.getElementsByClassName("waiting").length + document.getElementsByClassName("progress").length);

function press(el: HTMLElement | null, more: Partial<Pick<Job, "keys" | "target" | "x" | "y">> = {}): Job {
  return {
    id: ++seq, el, on: el, soon: false, said: el ? saying(el) : "", keys: "", target: null, x: null, y: null, ...more, at: performance.now(),
    works: [], held: 0, quiet: false, frames: 0, idle: 0, over: false, shown: false, ok: undefined, error: undefined, told: false, waits: -1, ring: null, pill: null, timer: undefined, ends: [],
  };
}

// ── work ──

/** Note work that starts now, for the press whose turn it is. The function it returns ends it: false when it failed (with
 *  the error), undefined when it was called off. */
export function clickWork(work: Work = {}): (ok?: boolean, error?: unknown) => void {
  const job = now;
  if (!job || job.over || mute) return () => {};
  const mine: Running = { ...work, since: performance.now() };
  if (job.waits < 0) job.waits = waitsNow();
  job.works.push(mine);
  if (work.cmd && NO_TICK.test(work.cmd)) job.quiet = true;
  job.frames = 0;
  working.add(job);
  if (job.el) byControl.set(job.el, job);
  if (!job.shown && job.timer === undefined) job.timer = later(() => { job.timer = undefined; show(job); }, Math.max(0, RING_MS - (performance.now() - job.at)));
  let ended = false;
  return (ok, error) => {
    if (ended) return;
    ended = true;
    job.works.splice(job.works.indexOf(mine), 1);
    job.ok = ok;
    job.error = ok === false ? error : undefined;
    enter(job);
    rest(job);
  };
}

/** Nothing of it runs right now: over, unless what it does next starts more in this turn or after a short timer. */
function rest(job: Job) {
  if (job.works.length || job.over) return;
  const since = job.idle = performance.now();
  nextTask(() => {
    if (job.works.length || job.over || job.idle !== since) return;
    if (!job.held) finish(job); else later(() => { if (!job.works.length && job.idle === since) finish(job); }, CARRY_MS);
  });
}

function finish(job: Job) {
  if (job.over) return;
  job.over = true;
  clearTimeout(job.timer);
  working.delete(job);
  showing.delete(job);
  if (job.el && byControl.get(job.el) === job) byControl.delete(job.el);
  const ring = job.ring;
  if (ring) {
    if (job.ok !== true || job.quiet || job.on?.matches(STATEFUL)) ring.end(false);
    // the page draws the new state a moment later: a control that says something else then has shown the result
    else later(() => ring.end(!job.el || saying(job.el) === job.said), REDRAW_MS);
  }
  job.ring = null;
  const pill = job.pill;
  if (pill) {
    // words that only say what it waited for are over with it: a tick beside "Waiting" says two things
    if (job.ok !== true || /^Waiting\b/.test(english(pill.what))) drop(job);
    else {
      pill.state = "done";
      pill.progress = pill.progress === null ? null : 1;
      later(() => drop(job), DONE_MS);
      emit();
    }
  }
  if (job.ok === false && !job.told) untold?.(job.error);
  for (const f of job.ends) f(job.ok === true);
}

/** How many presses have work under way (the demo's click sweep asks). */
export const pressesNow = () => working.size;

/** Hears a failure that nothing on screen told of: whoever handled it threw it away. */
let untold: ((e: unknown) => void) | null = null;
export function onUntold(f: (e: unknown) => void) { untold = f; }

/** The press whose turn it is, told of from here: a message or window says how it went. Its pill, for the message to take
 *  the place of, or null. */
export function told(): Pill | null {
  const job = now;
  if (!job || mute) return null;
  job.told = true;
  const pill = job.pill;
  if (pill) drop(job);
  return pill;
}

/** Call `f` once the press whose turn it is has nothing more running: at once when it started nothing. `ok`: it did
 *  something, and that worked. */
export function whenOver(f: (ok: boolean) => void) {
  const job = now;
  if (!job) { f(false); return; }
  nextTask(() => { if (job.over || !job.works.length && !job.held) f(job.ok === true); else job.ends.push(f); });
}

/** What was pressed goes away with the press (a menu's item, a list's option), and it acts for `el`, which carries the
 *  ring for it. `soon`: the words come with the ring, since `el` isn't what was pressed. */
export function actsFor(el: Element | null | undefined, soon: boolean) {
  if (!now || !(el instanceof HTMLElement) || el === document.body || el.matches("main, .page, .app, .view")) return;
  now.on = el;
  now.soon = soon;
}

/** A page or window opened: what its parts load as they appear is the page loading, not the click still working. The press
 *  loses its turn with it: a part that appears a moment later, in the same task, isn't its work either. */
export function opened() {
  if (now) now.told = true;
  now = null;
  mute = true;
  queueMicrotask(() => { mute = false; });
}

/** Run `f`, whose work nobody waits for (a list read again, a count), so the press it comes from shows nothing for it. */
export function background<T>(f: () => T): T {
  const was = mute;
  mute = true;
  try { return f(); } finally { mute = was; }
}

// ── what shows ──

let pills: Pill[] = [];
const subs = new Set<() => void>();
const emit = () => { pills = [...pills]; subs.forEach((f) => f()); };
/** The pills to draw, oldest first. */
export const pillsNow = () => pills;
export const onPills = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
function drop(job: Job) {
  const pill = job.pill;
  job.pill = null;
  if (pill && pills.includes(pill)) { pills = pills.filter((p) => p !== pill); emit(); }
}

/** The player doesn't want to see this one any more. The work goes on, and the title bar still names it. */
export function hidePill(id: number) {
  for (const job of showing) if (job.pill?.id === id) { job.told = true; drop(job); }
}

/** A control that is still there to be seen, and not in a window that is on its way out. */
const there = (el: HTMLElement | null): el is HTMLElement => !!el && el.isConnected && el.getClientRects().length > 0 && !el.closest(".gone");

/** A mod's card or its picture. A click there opens the details in the same moment, so it never shows a ring or a tick, and
 *  another click is never taken for the same one. What its menu started gets the pill (`soon`). */
const THUMBS = ".mod-card, .mod-card-hit, .gb-card, .gb-banner-slide";
const isThumb = (el: Element | null) => !!el && el.matches(THUMBS);

function show(job: Job) {
  if (job.over || job.shown || !job.works.length) return;
  job.shown = true;
  showing.add(job);
  if (isThumb(job.on)) { if (job.x !== null && !job.soon) job.told = true; }
  else if (job.on ? there(job.on) : job.x !== null && !job.keys) job.ring = drawRing(job.on, job.x, job.y);
  look(job);
  if (showing.size === 1) later(tick, LOOK_MS);
}

function tick() {
  for (const job of [...showing]) look(job);
  if (showing.size) later(tick, LOOK_MS);
}

/** Bring what shows of a job up to date. */
function look(job: Job) {
  if (job.ring && job.on && !there(job.on)) { job.ring.end(false); job.ring = null; }
  const work = job.works.find((w) => w.what) ?? job.works[0];
  const progress = work?.cmd ? progressOf(work.cmd) : null, steps = work?.cmd ? stepsOf(work.cmd) : null;
  job.ring?.progress(progress);
  // it says something else now (Stop): still working, and a press on it is a new one
  job.ring?.free(job.on === job.el && changed(job));
  if (!work) return;
  // the Play button says it all by itself: no message while a game starts or closes (owner, 2026-12-25)
  if (job.works.some((w) => w.cmd && PLAYS.test(w.cmd))) { job.told = true; if (job.pill) drop(job); return; }
  // words of its own came up on the page it's on (a Waiting, a bar): the pill would only say it again
  const ownWords = !!job.ring && job.waits >= 0 && waitsNow() > job.waits;
  if (!job.pill && !job.told && (!job.ring || job.soon || (performance.now() - job.at >= WORDS_MS && !ownWords))) {
    job.pill = { id: job.id, what: "", hold: "", since: Date.now() - (performance.now() - job.at), progress: null, steps: null, state: "works", pulses: 0 };
    pills = [...pills, job.pill];
  }
  const pill = job.pill;
  if (!pill) return;
  const what = work.what ?? pill.what, hold = work.hold ?? "";
  if (pill.what === what && pill.hold === hold && pill.progress === progress && pill.steps?.done === steps?.done && pill.steps?.total === steps?.total) { emit(); return; }
  Object.assign(pill, { what, hold, progress, steps });
  emit();
}

/** The press whose turn it is, for `stillOn` later. */
export const pressNow = () => (mute ? null : now);
/** The same thing was asked for from somewhere else (Ctrl+Z while the toast's Undo runs): `job` shows it's still on it.
 *  False when it isn't any more. */
export function stillOn(job: Job | null): boolean {
  if (!job || job.over || !working.has(job)) return false;
  if (now) now.told = true;
  pulse(job);
  return true;
}

/** What was pressed can't start because something else still runs: everything that carries a ring shows it's still on it.
 *  For a handler that does one thing at a time (`if (busy) { stillBusy(); return; }`). Returns what the work beside
 *  `near`, in the same window or part of the page, is doing. */
export function stillBusy(near?: Element): string | null {
  if (now) now.told = true;
  for (const job of working) pulse(job);
  for (const el of document.querySelectorAll("[data-wait]:not([data-wait=done])")) if (!byControl.has(el)) pulseRing(el);
  const part = near?.closest(PART);
  return part ? [...working].reverse().find((j) => j.on?.closest(PART) === part)?.works.find((w) => w.what)?.what ?? null : null;
}
const PART = ".dialog, .drawer, .popover, .panel, .page, .side, .titlebar";

/** `el` carries a ring: a press on it is answered by that. */
export const waitsOn = (el: Element) => el.hasAttribute("data-wait");

/** Pressed again while it works. */
function pulse(job: Job) {
  if (!job.shown) { clearTimeout(job.timer); job.timer = undefined; show(job); }
  job.ring?.pulse();
  if (job.pill) { job.pill.pulses++; emit(); }
}

// ── whose press it is ──

const CONTROL = "button, a[href], summary, [role=button], [role=tab], [role=menuitem], [role=option], [role=radio], [role=switch], [role=link], label.toggle, label.check, .select";
/** The control a click on `t` presses. */
export function controlOf(t: EventTarget | null): HTMLElement | null {
  const el = t instanceof Element ? t : null;
  // a mod's name and the rest of its card lie beside the button with its picture, and open the same details
  return el ? el.closest<HTMLElement>("label.toggle, label.check") ?? el.closest<HTMLElement>(CONTROL) ?? el.closest<HTMLElement>(".mod-card") : null;
}
const STATES = ["aria-label", "aria-pressed", "aria-checked", "aria-selected", "aria-expanded", "title"];
/** What a control says it is, without its numbers: a count going up doesn't make it another one. */
const saying = (el: Element) => `${(el.textContent ?? "").slice(0, 200)}|${STATES.map((a) => (a === "title" ? "" : el.getAttribute(a) ?? "")).join("|")}`.replace(/[\d.,%]+/g, "#");
/** The app itself marked it busy (kit `busy`), so it takes no press whatever it says meanwhile. */
const markedBusy = (el: Element) => el.getAttribute("aria-busy") === "true" && !ringSaysBusy(el);
/** It turned into another control, or its state changed at once: pressing it now asks for something else. A switch and a
 *  box always wait for their answer. */
const changed = (job: Job) => !!job.el && !job.el.matches("label.toggle, label.check") && !markedBusy(job.el) && saying(job.el) !== job.said;
/** The job a press on `el` would start a second time. */
function sameJob(el: HTMLElement | null): Job | null {
  const job = el ? byControl.get(el) : undefined;
  return job && !job.over && !isThumb(el) && !el!.hasAttribute("data-again") && !changed(job) ? job : null;
}

const TEXT = /^(?:text|search|url|email|password|tel|number|date|time)$/;
const typesIn = (t: EventTarget | null) => t instanceof HTMLTextAreaElement || (t instanceof HTMLInputElement && TEXT.test(t.type)) || (t instanceof HTMLElement && t.isContentEditable);
const slides = (t: EventTarget | null) => t instanceof HTMLInputElement && (t.type === "range" || t.type === "color");
const comboOf = (e: KeyboardEvent) => [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Win", e.key.length === 1 ? e.key.toLowerCase() : e.key].filter(Boolean).join("+");

const stop = (e: Event) => { e.preventDefault(); e.stopImmediatePropagation(); };

/** The shortcut already under way: the same keys, and for a key on a thing (Del on a card) the same thing. */
function sameKeys(keys: string, target: EventTarget | null): Job | null {
  if (!keys) return null;
  const everywhere = /^(?:Ctrl|Alt|Win)\+|^F\d+$|^pad /.test(keys);
  for (const job of working) if (job.keys === keys && (everywhere || job.target === target)) return job;
  return null;
}

/** Run `f` as the answer to an input the page has no event for: a controller button, files dropped from outside, a link
 *  another program handed over. The same `keys` pressed again while its work goes on only pulse it. */
export function pressed(keys: string, f: () => void) {
  const again = sameKeys(keys, null);
  if (again) { pulse(again); return; }
  enter(press(null, { keys }));
  f();
}

/** The press the mouse or a key is in the middle of: down, up and click are one. */
let held: Job | null = null;

function onPointer(e: Event) {
  const p = e as PointerEvent;
  if (e.type === "pointerdown") {
    const el = controlOf(e.target);
    held = press(el, { x: p.clientX, y: p.clientY });
    // a disabled button never gets a click: this is all that is heard of a second press on one that works
    if (el?.matches(":disabled")) { const again = byControl.get(el); if (again && !again.over) pulse(again); else pulseRing(el); }
  } else if (held && held.x !== null && e.type === "pointerup" && Math.hypot(p.clientX - held.x, p.clientY - held.y!) > 8) {
    // let go somewhere else: the end of a drag, and what it was dropped on isn't what was pressed
    held = press(null, { keys: "drop" });
  }
  enter(held);
}

function onClick(e: MouseEvent) {
  const el = controlOf(e.target);
  const again = sameJob(el);
  // work that began earlier in this same press (a key handler that reads a setting before the key's click, the click a
  // label passes on to its box) isn't a press before this one: only a job without the turn is
  if (again && again !== now) { stop(e); pulse(again); return; }
  // the ring a busy control already carries (kit `busy`), whoever started it
  if (el && markedBusy(el) && !byControl.has(el)) { stop(e); pulseRing(el); return; }
  if (el && e.detail === 0 && (held?.el !== el || held.x === null || performance.now() - held.at > 1500)) flashPress(el);
  const mine = held?.el === el && held.works.length ? held : press(el, e.detail === 0 && !e.clientX && !e.clientY ? {} : { x: e.clientX, y: e.clientY });
  held = mine;
  enter(mine);
}

function onKey(e: KeyboardEvent) {
  if (e.isComposing) return;
  const plain = !e.ctrlKey && !e.altKey && !e.metaKey, typing = typesIn(e.target);
  // typing answers itself, and what it looks up shows its own wait
  if (typing && plain && e.key !== "Enter" && e.key !== "Escape" && !/^F\d+$/.test(e.key)) { enter(null); return; }
  const el = plain && !typing && (e.key === "Enter" || e.key === " ") ? controlOf(e.target) : null;
  const keys = el || typing && plain ? "" : comboOf(e);
  const again = el ? sameJob(el) : sameKeys(keys, e.target);
  if (again) { stop(e); if (!e.repeat) pulse(again); return; }
  const mine = press(el, { keys, target: e.target });
  if (el) held = mine;
  enter(mine);
}

/** Space clicks when it's let go: that click is the press's too. */
function onKeyUp(e: KeyboardEvent) {
  if (e.key === " " && held?.el && held.el === controlOf(e.target)) enter(held);
}

/** A field that saves as it loses the focus: the save is the field's, not the thing's that was clicked next. */
function onLeave(e: FocusEvent) {
  if (!typesIn(e.target)) return;
  const was = now;
  enter(press(e.target as HTMLElement));
  window.addEventListener("focusout", () => { if (was) enter(was); else now = null; }, { once: true });
}

let installed = false;
/** Hear every press in this window. Called once, before anything draws. */
export function installClickWait() {
  if (installed || typeof window === "undefined") return;
  installed = true;
  carry();
  const on = <K extends keyof WindowEventMap>(type: K, f: (e: WindowEventMap[K]) => void) => window.addEventListener(type, f, true);
  on("pointerdown", onPointer); on("mousedown", onPointer); on("pointerup", onPointer); on("mouseup", onPointer);
  on("click", onClick); on("keydown", onKey); on("keyup", onKeyUp); on("focusout", onLeave);
  on("dblclick", (e) => enter(press(controlOf(e.target), { x: e.clientX, y: e.clientY })));
  on("contextmenu", (e) => enter(press(controlOf(e.target))));
  on("drop", () => enter(press(null, { keys: "drop" })));
  on("paste", (e) => enter(typesIn(e.target) ? null : press(null, { keys: "paste" })));
  // letters in a field and the steps of a slider answer themselves
  on("input", (e) => { if (typesIn(e.target) || slides(e.target)) enter(null); });
}

/** Keep the turn across what a job waits for besides calls: a short timer, a frame, a promise of the browser's own. */
function carry() {
  const set = window.setTimeout.bind(window), clear = window.clearTimeout.bind(window), frame = window.requestAnimationFrame.bind(window), noFrame = window.cancelAnimationFrame.bind(window);
  setTimeoutRaw = (f, ms) => set(f, ms) as unknown as ReturnType<typeof setTimeout>;
  const timers = new Map<number, Job>(), frames = new Map<number, Job>();
  const mine = () => (now && !now.over && !mute ? now : null);
  const go = (job: Job, f: () => void) => {
    job.held--;
    if (!job.over) enter(job);
    try { f(); } finally { if (job.works.length === 0 && working.has(job)) rest(job); }
  };
  const letGo = (m: Map<number, Job>, id: number | undefined) => { const job = id === undefined ? undefined : m.get(id); if (job) { m.delete(id!); job.held--; } };
  window.setTimeout = ((f: TimerHandler, ms?: number, ...args: unknown[]) => {
    const job = mine();
    if (!job || typeof f !== "function" || (ms ?? 0) > CARRY_MS) return set(f, ms, ...args);
    job.held++;
    const id = set(() => { timers.delete(id); go(job, () => { f(...args); }); }, ms);
    timers.set(id, job);
    return id;
  }) as typeof window.setTimeout;
  window.clearTimeout = ((id?: number) => { letGo(timers, id); clear(id); }) as typeof window.clearTimeout;
  window.requestAnimationFrame = (f) => {
    const job = mine();
    // an animation asks for frame after frame; a job waits for one or two
    if (!job || job.frames >= 4) return frame(f);
    job.held++; job.frames++;
    const id = frame((t) => { frames.delete(id); go(job, () => f(t)); });
    frames.set(id, job);
    return id;
  };
  window.cancelAnimationFrame = (id) => { letGo(frames, id); noFrame(id); };

  // promises of the browser's own: what they wait for is work like any other
  const promised = (owner: object | undefined, names: string[]) => {
    for (const name of names) {
      const real = (owner as Record<string, unknown> | undefined)?.[name];
      if (typeof real !== "function") continue;
      try {
        (owner as Record<string, unknown>)[name] = function (this: unknown, ...args: unknown[]) {
          const p = (real as (...a: unknown[]) => Promise<unknown>).apply(this, args);
          // Tauri's own requests carry the backend calls, which are counted where they're made
          if (!mine() || /^(?:https?:\/\/)?ipc[.:]/.test(String(args[0]))) return p;
          const end = clickWork();
          p.then(() => end(true), (e: unknown) => end(isCalledOff(e) ? undefined : false, e));
          return p;
        };
      } catch { /* not ours to wrap */ }
    }
  };
  promised(window, ["fetch", "createImageBitmap"]);
  promised(Response.prototype, ["json", "text", "arrayBuffer", "blob"]);
  promised(Blob.prototype, ["text", "arrayBuffer"]);
  promised(HTMLImageElement.prototype, ["decode"]);
  promised(typeof Clipboard === "undefined" ? undefined : Clipboard.prototype, ["read", "readText", "write", "writeText"]);
  promised(typeof SubtleCrypto === "undefined" ? undefined : SubtleCrypto.prototype, ["digest"]);
}

/** The error of something stopped on purpose (an aborted request), which isn't a failure. */
export const isCalledOff = (e: unknown) => e instanceof DOMException && e.name === "AbortError";
