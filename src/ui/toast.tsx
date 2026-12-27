// Toasts: short messages at the bottom of the window. One can carry an action (Undo, Redo, Open); an Undo toast
// turns into a Redo toast once used, like mail apps do. A toast holds still while the pointer is on it or one of its
// buttons has keyboard or controller focus (F6 or the controller's View + Y reach the newest one, lib/keys.ts).
// A toast is never taller than three lines of text: past that, the chevron beside Dismiss opens the rest in place,
// in a box that scrolls, with the raw part of a backend error (a path, Windows' own words) under it and a Copy button.
// A toast can end its text with a place (lib/where.ts) as a link, "Settings › GameBanana › Browse", that opens it:
// an Undo toast says where to change the thing back once the Undo is gone. The link is a button like the others for
// Tab, F6 and the controller, and it counts toward the three lines.
// While gachamod isn't in front (behind the game, minimized, in the tray), no toast's time runs and none is pushed out: they
// wait until the player is back, the oldest first when there are more than fit.
// While a mod's details are open in Mods, toasts sit above the bar at their bottom, which holds the mod's switch
// (useToastFloor), and come back down when they close.
// Under them, a pill says what a press is still working on (lib/clickWait.ts), with the same ring its control carries: once
// it takes over a second, or at once when there is no control to carry it. The toast that says how it went takes its place.
import { Fragment, memo, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type RefObject } from "react";
import { Icon } from "./Icon";
import { PadHint } from "./Pad";
import { TICK } from "./ring";
import { english, t, tb } from "../lib/i18n";
import { onCallDone } from "../lib/tauri";
import { STUCK_MS, seconds, useElapsed } from "../lib/activity";
import { hidePill, onPills, onUntold, pillsNow, told, type Pill } from "../lib/clickWait";
import { errorText, type ApiError } from "../lib/api/types";
import type { Place } from "../lib/where";

/** Pressed, a button is spent and its toast leaves (what it opened mustn't lie under it), unless the press gave the toast new
 *  words (Undo turns it into Redo) or `run` says false: nothing came of it, so it can be pressed again. */
export interface ToastAction { label: string; run: () => void | false | Promise<void | false> }
/** A setting that stands on the message as a tickbox, beside its buttons ("Always load"). */
export interface ToastTick { label: string; title: string; pref: { use: () => boolean }; change: (on: boolean) => void }
/** `keep`: newer toasts never push it out (a one-time offer); it still times out, unless `stays` leaves it there until
 *  it is closed. `onEnd` runs once when it leaves for any reason: used, dismissed, timed out or pushed out. `detail`:
 *  text kept behind the toast's expand, under the message (a path, an error code, what can cause it). `place`: where
 *  the thing it talks about lives, shown as a link at the end of the text. */
export interface ToastOpts { keep?: boolean; stays?: boolean; onEnd?: () => void; detail?: string; place?: Place; tick?: ToastTick }
/** A toast's tone: true for a failure, "info" for news that isn't a confirmation (a new version, Starting). */
export type ToastTone = boolean | "info";
/** `run` counts restarts of the time bar (a retoast). */
type Toast = { id: number; text: string; detail?: string; place?: Place; bad?: boolean; info?: boolean; action?: ToastAction; more?: ToastAction; tick?: ToastTick; ms: number; run: number; keep?: boolean; leaving?: boolean;
  /** Came while nobody looked: no newer one takes its place. */
  unseen?: boolean;
  /** It takes the place of the pill that said it was being worked on. */
  settles?: boolean };
let next = 1;
const MAX = 4;
const subs = new Set<(t: Toast) => void>();
const updates = new Set<(id: number, patch: Partial<Toast>) => void>();
const removers = new Set<(id: number) => void>();
const live = new Set<number>();
/** How often a toast got new words. */
const turned = new Map<number, number>();
/** The text of each toast on screen, so the same message twice refreshes the one showing instead of stacking. */
const texts = new Map<number, string>();
const ends = new Map<number, () => void>();
/** A toast is gone: forget it and run its onEnd. Safe to call twice. */
function ended(id: number) {
  live.delete(id);
  turned.delete(id);
  texts.delete(id);
  const f = ends.get(id);
  ends.delete(id);
  f?.();
}
const lifetime = (action?: ToastAction, bad?: boolean) => (action ? 9000 : bad ? 7000 : 4600);

const helpers: Array<{ test: (text: string) => boolean; action: ToastAction }> = [];
/** Give every toast whose text passes `test`, and has no button of its own, this button. The F10 note from the
 *  backend gets "Restart as administrator" this way (lib/elevation.ts). */
export function toastHelper(test: (text: string) => boolean, action: ToastAction) { helpers.push({ test, action }); }

/** Hears every toast as it shows, with its English (the console in src/dev/console logs them). */
const shown = new Set<(text: string, en: string, bad: boolean, action?: string) => void>();
export function onToastShown(f: (text: string, en: string, bad: boolean, action?: string) => void): () => void { shown.add(f); return () => { shown.delete(f); }; }

/** Recent backend errors with a raw part (crates/gacha-core error.rs, `parts`), by their whole English message. A
 *  toast of one shows its plain sentence and keeps the raw part behind its expand, so every `toast(errorText(e))`
 *  gets this without passing anything. Filled by Toasts while it's mounted. */
const briefs = new Map<string, { brief: string; detail: string }>();
function heard(e: unknown) {
  const x = e as Partial<ApiError> | null;
  if (!x || typeof x !== "object" || typeof x.message !== "string" || typeof x.detail !== "string" || !x.detail) return;
  briefs.delete(x.message);
  briefs.set(x.message, { brief: typeof x.brief === "string" && x.brief ? x.brief : x.message, detail: x.detail });
  for (const k of briefs.keys()) { if (briefs.size <= 40) break; briefs.delete(k); }
}

/** The words a toast shows, in the user's language, and their English: a backend error's plain sentence when it has
 *  a raw part, with that part as the detail unless the caller gave one. */
function words(text: string, detail?: string): { text: string; en: string; detail?: string } {
  // a message from the backend may still be English: show it in the user's language, but match helpers by its words
  text = tb(text);
  const en = english(text);
  const b = briefs.get(en);
  if (b) return { text: tb(b.brief), en: b.brief, detail: detail ?? b.detail };
  return { text, en, detail };
}

/** Show a short message. `tone`: true for a failure, "info" for news rather than a confirmation. With an action, it
 *  stays longer and offers its button; `more` adds a second, quieter one ("Don't show again"). Returns its id. */
export function toast(text: string, tone: ToastTone = false, action?: ToastAction, more?: ToastAction, opts?: ToastOpts): number {
  const bad = tone === true, info = tone === "info";
  const settles = !!told();
  const w = words(text, opts?.detail);
  const place = opts?.place;
  shown.forEach((f) => f(w.text, w.en, bad, action?.label));
  // a toast that links to its place already says where to go, so it takes no button from its words (lib/places.ts)
  if (!place) action ??= helpers.find((h) => h.test(w.en))?.action;
  // the same message while it still shows (a retry, a key held down): restart that one, with this toast's buttons
  if (!opts?.keep && !opts?.onEnd) {
    for (const [id, t] of texts) {
      if (t === w.text && live.has(id)) { change(id, w.text, w.detail, action, bad, more ?? null, place, opts?.tick); return id; }
    }
  }
  const t: Toast = { id: next++, text: w.text, detail: w.detail, place, bad, info, action, more, tick: opts?.tick, ms: opts?.stays ? Infinity : lifetime(action, bad), run: 0, keep: opts?.keep, settles };
  texts.set(t.id, w.text);
  if (opts?.onEnd) ends.set(t.id, opts.onEnd);
  subs.forEach((s) => s(t));
  return t.id;
}
function change(id: number, text: string, detail: string | undefined, action?: ToastAction, bad = false, more?: ToastAction | null, place?: Place, tick?: ToastTick) {
  told();
  texts.set(id, text);
  turned.set(id, (turned.get(id) ?? 0) + 1);
  updates.forEach((u) => u(id, { text, detail, place, action, tick, bad, ms: lifetime(action, bad), ...(more !== undefined ? { more: more ?? undefined } : {}) }));
}
/** Change a toast in place (an Undo that became a Redo, a count going up) and restart its timer. `more` replaces
 *  the second button when given, null takes it away, and leaving it out keeps it. `place` is the link at the end of
 *  the new text: left out, the toast has none, and so with `tick`. False when it has gone. */
export function retoast(id: number, text: string, action?: ToastAction, bad = false, more?: ToastAction | null, place?: Place, tick?: ToastTick): boolean {
  if (!live.has(id)) return false;
  const w = words(text);
  change(id, w.text, w.detail, action, bad, more, place, tick);
  return true;
}
/** Take a toast away now (its button did what it offered). */
export function dismissToast(id: number) {
  if (!live.has(id)) return;
  removers.forEach((r) => r(id));
}

// ── the floor: how far above the window's bottom edge the toasts sit, 0 for where they always are ──
let floor = 0;
const floorSubs = new Set<() => void>();
/** One for each drawer that is open, the last one on top (a mod's details over a problem's). */
const floors = new Map<object, number>();
const setFloor = (of: object, px: number | null) => {
  if (px === null) floors.delete(of); else floors.set(of, px);
  const top = [...floors.values()].at(-1) ?? 0;
  if (top === floor) return;
  floor = top;
  floorSubs.forEach((f) => f());
};
const onFloor = (f: () => void) => { floorSubs.add(f); return () => { floorSubs.delete(f); }; };

/** Keeps the toasts above the bar `ref` is in (a drawer's footer) while it's mounted, so a toast never covers what
 *  the bar holds. */
export function useToastFloor(ref: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const el = ref.current?.closest<HTMLElement>(".drawer-f") ?? ref.current;
    if (!el) return;
    const measure = () => setFloor(ref, Math.max(0, Math.round(window.innerHeight - el.getBoundingClientRect().top)));
    // its first answer comes with the bar's own layout, before anything is painted
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    window.addEventListener("resize", measure);
    return () => { watch.disconnect(); window.removeEventListener("resize", measure); setFloor(ref, null); };
  }, [ref]);
}

// ── whether the player looks at the window ──
const isAway = () => document.visibilityState === "hidden" || !document.hasFocus();
const onAway = (f: () => void) => {
  window.addEventListener("focus", f); window.addEventListener("blur", f); document.addEventListener("visibilitychange", f);
  return () => { window.removeEventListener("focus", f); window.removeEventListener("blur", f); document.removeEventListener("visibilitychange", f); };
};
/** The toasts on screen: all that came while the player looked, and as many of the others as fit, the oldest first. */
export function inView<T extends { unseen?: boolean; leaving?: boolean }>(list: T[], max = MAX): T[] {
  let room = Math.max(1, max - list.filter((x) => !x.unseen && !x.leaving).length);
  return list.filter((x) => x.leaving || !x.unseen || room-- > 0);
}

/** Whether what's going on with a toast keeps it up. Focus a click left behind doesn't count, only keyboard or
 *  controller focus (styles/hover.test.ts says why): clicking Undo leaves focus on the button that turns into Redo, and
 *  the toast must still time out once the pointer leaves. */
export const staysUp = (why: ReadonlySet<string>, keys: boolean): boolean =>
  why.has("hover") || why.has("open") || why.has("busy") || (why.has("focus") && keys);

/** Drawn again only when its toasts change, not with every page change: each toast measures its text after drawing,
 *  and a measure in the middle of a page change makes the browser lay out the new page then and there. */
export const Toasts = memo(function Toasts() {
  const [list, setList] = useState<Toast[]>([]);
  // why each toast holds still: "hover", "focus", "open" (its whole text is out), "busy" (its button's work runs)
  const holds = useRef(new Map<number, Set<string>>());
  const [held, setHeld] = useState<ReadonlySet<number>>(new Set());
  const leaveRef = useRef<(id: number) => void>(() => {});
  const listRef = useRef(list);
  listRef.current = list;
  const unhold = (id: number) => {
    holds.current.delete(id);
    setHeld((s) => { if (!s.has(id)) return s; const n = new Set(s); n.delete(id); return n; });
  };
  useEffect(() => {
    const leave = (id: number) => {
      ended(id);
      unhold(id);
      setList((l) => l.map((x) => x.id === id ? { ...x, leaving: true } : x));
      window.setTimeout(() => setList((l) => l.filter((x) => x.id !== id)), 220);
    };
    leaveRef.current = leave;
    const add = (t: Toast) => {
      live.add(t.id);
      setList((l) => {
        const shown = l.filter((x) => !x.leaving);
        // the newest ones stay, and kept ones (or one being read, opened) never go: drop the oldest of the rest
        const keeps = (x: Toast) => !!x.keep || !!x.unseen || !!holds.current.get(x.id)?.has("open");
        const kept = shown.filter(keeps);
        const rest = shown.filter((x) => !keeps(x));
        const room = Math.max(0, MAX - 1 - kept.length);
        const stay = new Set([...kept, ...rest.slice(rest.length - room)]);
        const out = shown.filter((x) => stay.has(x));
        for (const x of shown) if (!stay.has(x)) { ended(x.id); holds.current.delete(x.id); }
        return [...out, isAway() ? { ...t, unseen: true } : t];
      });
    };
    // a new text or button starts the time bar again (`run`), even when the text and time are the same as before
    const patch = (id: number, p: Partial<Toast>) => setList((l) => l.map((x) => x.id !== id ? x : { ...x, ...p, leaving: false, run: x.run + 1 }));
    const remove = (id: number) => leave(id);
    subs.add(add); updates.add(patch); removers.add(remove);
    const off = onCallDone((c) => { if (!c.ok) heard(c.error); });
    // what a press started failed and nothing said so: whatever handled it threw the error away
    onUntold((e) => {
      const said = errorText(e);
      window.setTimeout(() => { if (said && !document.body.innerText.includes(words(said).text)) toast(said, true); }, 60);
    });
    // the controller's right stick and triggers scroll an opened toast while focus is in it (lib/gamepad.ts sends
    // "padscroll" to the page first; cancelling it keeps the page still)
    const pad = (e: Event) => {
      const box = document.activeElement?.closest(".toast[data-open]")?.querySelector<HTMLElement>(":scope > .tt");
      if (!box || box.scrollHeight <= box.clientHeight + 1) return;
      e.preventDefault();
      box.scrollBy({ top: Number((e as CustomEvent).detail) || 0, behavior: "instant" });
    };
    document.addEventListener("padscroll", pad);
    return () => { subs.delete(add); updates.delete(patch); removers.delete(remove); off(); document.removeEventListener("padscroll", pad); };
  }, []);

  const hold = (id: number, why: string, on: boolean) => {
    if (!listRef.current.some((x) => x.id === id && !x.leaving)) return;
    const set = holds.current.get(id) ?? new Set<string>();
    if (on) set.add(why); else set.delete(why);
    holds.current.set(id, set);
    const now = staysUp(set, document.documentElement.classList.contains("kbd") || document.documentElement.classList.contains("pad"));
    setHeld((s) => { if (s.has(id) === now) return s; const n = new Set(s); if (now) n.add(id); else n.delete(id); return n; });
  };
  const close = (id: number) => { ended(id); unhold(id); setList((l) => l.filter((x) => x.id !== id)); };
  const lift = useSyncExternalStore(onFloor, () => floor);
  const working = useSyncExternalStore(onPills, pillsNow);
  const away = useSyncExternalStore(onAway, isAway);

  return (
    <div className="toasts" role="status" aria-live="polite" style={lift ? { bottom: `calc(${lift}px + var(--s-3))` } : undefined}>
      {inView(list).map((item, i, all) => (
        <Fragment key={item.id}>
          {/* a controller's View and Y go to the newest one's button (lib/keys.ts focusToast) */}
          {item.action && i === all.length - 1 && !working.length && <span className="toast-pad"><PadHint keys={[["view", "y"]]} /></span>}
          <ToastView item={item} held={away || held.has(item.id)} hold={(why, on) => hold(item.id, why, on)}
            close={() => close(item.id)} done={() => leaveRef.current(item.id)} />
        </Fragment>
      ))}
      {together(working).map(([pill, n]) => <PillView key={`w${pill.id}`} pill={pill} n={n} />)}
    </div>
  );
});

/** The newest pills, those that say the same thing as one. */
function together(pills: Pill[]): Array<[Pill, number]> {
  const by = new Map<string, [Pill, number]>();
  for (const p of pills) { const k = `${p.state}${p.what}`, one = by.get(k); if (one) one[1]++; else by.set(k, [p, 1]); }
  return [...by.values()].slice(-3);
}

/** What a press is still working on: the ring, what it does, how far it is, and past ten seconds what can hold it up. A
 *  screen reader hears the words once, not every step. */
function PillView({ pill, n }: { pill: Pill; n: number }) {
  const works = pill.state === "works";
  const s = useElapsed(pill.since, works);
  const what = pill.what || t("Working");
  const far = !works ? what : pill.steps ? t("{what}, {done} of {total}", { what, done: pill.steps.done, total: pill.steps.total })
    : pill.progress !== null ? t("{what}, {percent}%", { what, percent: Math.floor(pill.progress * 100) }) : what;
  return (
    <div className={`toast work${works ? "" : " is-done"}`}>
      <span key={pill.pulses} className={`wait-ring is-still${pill.pulses ? " pulse" : ""}${works ? "" : " is-done"}`} data-far={pill.progress !== null || undefined}
        style={pill.progress === null ? undefined : { "--ring-p": Math.max(0.03, pill.progress) } as CSSProperties} aria-hidden="true">
        <span className="spin" /><svg className="wait-tick" viewBox="0 0 16 16"><path d={TICK} pathLength={1} /></svg>
      </span>
      <span className="tt">
        <span className="sr-only">{what}</span>
        <span aria-hidden="true">{far}{n > 1 ? ` (${n})` : ""}{works && s >= 3 ? ` (${seconds(s)})` : ""}</span>
        {works && s * 1000 >= STUCK_MS && pill.hold && <span className="pill-hold">{pill.hold}</span>}
      </span>
      {works && <button type="button" className="toast-x" aria-label={t("Hide")} title={t("Hide this. The work goes on, and the title bar shows it")} onClick={() => hidePill(pill.id)}><Icon name="x" size={12} /></button>}
    </div>
  );
}

/** One toast. Its text is cut at three lines; when that hides some of it, or it has a detail, the chevron opens the
 *  rest in place. When its buttons would squeeze the text into a narrow column, they go on a row of their own under
 *  it (data-stack). */
function ToastView({ item, held, hold, close, done }: { item: Toast; held: boolean; hold: (why: string, on: boolean) => void; close: () => void; done: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const tt = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  const [cut, setCut] = useState(false);
  const [copied, setCopied] = useState(false);
  const acts = !!(item.action || item.more || item.tick);
  const where = item.place?.text ?? "";
  // what the layout was worked out for: new words or buttons start it again
  const laid = useRef("");
  const shape = `${item.text}\n${where}\n${item.action?.label ?? ""}\n${item.more?.label ?? ""}\n${item.tick?.label ?? ""}`;

  // new words close it again
  const words = useRef(item.text);
  useLayoutEffect(() => {
    if (words.current === item.text) return;
    words.current = item.text;
    if (!open) return;
    setOpen(false);
    hold("open", false);
    const el = ref.current;
    if (el) shut(el);
  }, [item.text]); // eslint-disable-line react-hooks/exhaustive-deps

  useLayoutEffect(() => {
    const el = ref.current, box = tt.current;
    if (!el || !box || el.hasAttribute("data-open")) return;
    if (laid.current !== shape) { laid.current = shape; el.removeAttribute("data-stack"); }
    const cs = getComputedStyle(box);
    const em = parseFloat(cs.fontSize) || 14;
    const line = parseFloat(cs.lineHeight) || em * 1.4;
    // the text wraps and its column is under about 16 characters' worth of em: the buttons move under it
    if (acts && !el.hasAttribute("data-stack") && box.scrollHeight > line * 1.5 && box.clientWidth < em * 16) el.setAttribute("data-stack", "");
    setCut(box.scrollHeight > box.clientHeight + 1);
  });

  // the slide runs once the buttons the open toast has (Copy) are in place
  const first = useRef(true);
  useLayoutEffect(() => {
    if (first.current) { first.current = false; return; }
    if (ref.current) unfold(ref.current, open);
  }, [open]);

  const toggle = () => {
    const now = !open;
    setOpen(now);
    setCopied(false);
    hold("open", now);
    if (!now) tt.current?.scrollTo({ top: 0 });
  };
  const copy = () => {
    const said = where ? `${item.text} ${where}` : item.text;
    const text = item.detail ? `${said}\n${item.detail}` : said;
    navigator.clipboard.writeText(text).then(() => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    }).catch(() => {});
  };
  // while its action works (putting back a whole library) the toast stays, and its button carries the ring
  const act = () => {
    const words = turned.get(item.id) ?? 0;
    const over = (r: void | false) => { if (r !== false && (turned.get(item.id) ?? 0) === words) done(); };
    const work = item.action!.run();
    if (!work) { over(work); return; }
    hold("busy", true);
    void work.then(over).finally(() => hold("busy", false));
  };
  const icon = item.bad ? "warn" : english(item.action?.label ?? "") === "Redo" ? "redo" : item.info ? "info" : "check";
  // what went wrong stands there whole: only news folds its second half away
  const folds = cut || (!!item.detail && !item.bad);

  return (
    <div ref={ref} className={`toast${item.bad ? " bad" : item.info ? " info" : ""}${item.action ? " act" : ""}${item.leaving ? " gone" : ""}${item.settles ? " settles" : ""}`}
      onMouseEnter={() => hold("hover", true)} onMouseLeave={() => hold("hover", false)}
      onFocus={() => hold("focus", true)}
      onBlur={(e) => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) hold("focus", false); }}>
      <Icon name={icon} />
      {/* open, the text scrolls inside its box, so it takes focus for the arrow keys */}
      <span ref={tt} className="tt" key={item.text} tabIndex={open ? 0 : undefined}>
        {item.text}
        {item.place && <>{" "}<button type="button" className="toast-link" title={item.place.tip} onClick={() => { item.place!.open(); done(); }}>{where}</button></>}
        {item.detail && <span className="tt-detail">{item.detail}</span>}
      </span>
      {acts && (
        <span className="toast-acts">
          {item.tick && <Tick tick={item.tick} done={done} />}
          {item.action && <button type="button" className="toast-act" onClick={act}>{item.action.label}</button>}
          {item.more && <button type="button" className="toast-act toast-more" onClick={() => { void item.more!.run(); close(); }}>{item.more.label}</button>}
        </span>
      )}
      {open && (
        <button type="button" className="toast-x toast-copy" aria-label={t("Copy the message")} title={copied ? t("Copied") : t("Copy the message")} onClick={copy}>
          <Icon name={copied ? "check" : "copy"} size={12} />
        </button>
      )}
      {folds && (
        <button type="button" className="toast-x toast-fold" aria-expanded={open} aria-label={open ? t("Show less") : t("Show the whole message")}
          title={open ? t("Show less") : t("Show the whole message")} onClick={toggle}>
          <Icon name="chevron" size={12} />
        </button>
      )}
      <button type="button" className="toast-x" aria-label={t("Dismiss")} title={t("Dismiss")} onClick={close}><Icon name="x" size={12} /></button>
      {item.ms < Infinity && <Life key={item.run} ms={item.ms} paused={!!item.leaving || held} onDone={done} />}
    </div>
  );
}

/** Ticked, it does what the message offers, so the message goes once the tick was seen. */
function Tick({ tick, done }: { tick: ToastTick; done: () => void }) {
  const on = tick.pref.use();
  return (
    <label className={`check toast-tick${on ? " on" : ""}`} title={tick.title}>
      <input type="checkbox" checked={on} onChange={(e) => { const v = e.target.checked; tick.change(v); if (v) window.setTimeout(done, 900); }} />
      <span className="check-box" aria-hidden="true"><Icon name="check" /></span>
      <span className="check-t">{tick.label}</span>
    </label>
  );
}

/** Whether each toast was last asked to show its text whole, and the slide doing it. */
const folds = new WeakMap<HTMLElement, { open: boolean; anim?: Animation }>();

/** Show a toast's whole text in its box, or cut it at three lines again, sliding the text's height between the two.
 *  Toasts sit on the bottom of the window, so the text grows upward while the icon and buttons stay where they were. */
function unfold(el: HTMLElement, open: boolean) {
  const tt = el.querySelector<HTMLElement>(":scope > .tt");
  const f = folds.get(el) ?? { open: false };
  if (!tt || f.open === open) return;
  f.open = open;
  folds.set(el, f);
  const height = () => parseFloat(getComputedStyle(tt).height);
  // mid-slide this reads where the slide has got to, so turning back starts from there
  const from = height();
  f.anim?.cancel();
  f.anim = undefined;
  if (open && !el.hasAttribute("data-open")) pin(el);
  el.toggleAttribute("data-open", open);
  const to = height();
  // shrinking, it stays whole until the slide ends, so the lines being hidden don't vanish first
  if (!open) el.setAttribute("data-open", "");
  const motion = document.documentElement.dataset.motion;
  if (Math.abs(to - from) < 1 || motion === "reduced" || motion === "0") { if (!open) settle(el); return; }
  const cs = getComputedStyle(el);
  const frames = [{ height: `${from}px` }, { height: `${to}px` }];
  const duration = toMs(cs.getPropertyValue(open ? "--dur-slow" : "--dur"), open ? 280 : 180);
  let a: Animation;
  try { a = tt.animate(frames, { duration, easing: cs.getPropertyValue(open ? "--ease-out" : "--ease").trim() || "ease-out" }); }
  catch { a = tt.animate(frames, { duration, easing: "ease-out" }); }
  f.anim = a;
  a.onfinish = () => { f.anim = undefined; if (!open) settle(el); };
}

/** Back to the cut layout: no pinned buttons. */
function settle(el: HTMLElement) {
  el.removeAttribute("data-open");
  for (const c of pinned(el)) c.style.removeProperty("--below");
}

/** Closed at once, without a slide (its words changed). */
function shut(el: HTMLElement) {
  folds.get(el)?.anim?.cancel();
  folds.delete(el);
  settle(el);
}

/** The parts of a toast that stay put while its text grows: the icon and buttons on the text's row. Buttons on a row
 *  of their own (data-stack) don't move anyway. */
function pinned(el: HTMLElement): HTMLElement[] {
  const own = [...el.querySelectorAll<HTMLElement>(":scope > .i, :scope > .toast-x")];
  return el.hasAttribute("data-stack") ? own : [...own, ...el.querySelectorAll<HTMLElement>(":scope > .toast-acts > *")];
}

/** Fix each part on the text's row at its distance from the bottom of that row, as the cut layout centred it. */
function pin(el: HTMLElement) {
  const box = el.getBoundingClientRect();
  // the entry animation may still be scaling the toast
  const k = el.offsetHeight ? box.height / el.offsetHeight : 1;
  const parts = pinned(el);
  const tt = el.querySelector<HTMLElement>(":scope > .tt");
  // the row's bottom is the bottom of its tallest part
  const floor = Math.max(...[...parts, ...(tt ? [tt] : [])].map((c) => c.getBoundingClientRect().bottom));
  for (const c of parts) c.style.setProperty("--below", `${(floor - c.getBoundingClientRect().bottom) / k}px`);
}

/** A CSS time token ("280ms", ".28s") in ms. */
function toMs(v: string, fallback: number): number {
  const s = v.trim(), n = parseFloat(s);
  if (!Number.isFinite(n)) return fallback;
  return s.endsWith("ms") ? n : s.endsWith("s") ? n * 1000 : n;
}

/** After the pointer or focus leaves a toast, it stays at least this long to finish reading. */
const GRACE = 2400;

/** The time bar along a toast's bottom edge, and its clock: the toast leaves when the bar runs out, so the two can't
 *  drift apart. Paused, it stands still; let go with little time left, it runs the last part over GRACE. */
function Life({ ms, paused, onDone }: { ms: number; paused: boolean; onDone: () => void }) {
  const ref = useRef<HTMLElement>(null);
  const anim = useRef<Animation | null>(null);
  // the running bar: from this width to none over this many ms
  const span = useRef({ from: 1, dur: ms });
  const done = useRef(onDone);
  done.current = onDone;
  const pausedRef = useRef(paused);
  pausedRef.current = paused;
  const start = (from: number, dur: number) => {
    anim.current?.cancel();
    const el = ref.current;
    if (!el) return;
    span.current = { from, dur };
    const a = el.animate([{ transform: `scaleX(${from})` }, { transform: "scaleX(0)" }], { duration: Math.max(1, dur), easing: "linear", fill: "forwards" });
    a.onfinish = () => done.current();
    if (pausedRef.current) a.pause();
    anim.current = a;
  };
  useEffect(() => {
    start(1, ms);
    return () => { anim.current?.cancel(); anim.current = null; };
  }, [ms]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    const a = anim.current;
    if (!a) return;
    if (paused) { if (a.playState === "running") a.pause(); return; }
    if (a.playState !== "paused") return;
    const { from, dur } = span.current;
    const at = Math.min(dur, Number(a.currentTime ?? 0));
    const left = dur - at;
    if (left >= GRACE) a.play();
    else start(from * (left / dur), GRACE);
  }, [paused]); // eslint-disable-line react-hooks/exhaustive-deps
  return <i ref={ref} className="t-life" aria-hidden="true" />;
}
