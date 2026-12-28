// The start and its opening. From the first moment the window shows the first screen (first.ts): the opening's own first
// frame, and over it the name, a tip and a turning ring (on Windows the program shows it, src-tauri firstscreen.rs, over
// this page; elsewhere the page does, `ownFirst` below). Behind it the app
// loads and draws its first page. Then the opening gets ready: everything it draws is drawn once, unseen, because WebView2
// compiles a shader the first time each kind of drawing is used, 40 to 300 ms each, and the frames wait for it. Only then
// the words go and the opening plays, from its first frame to its last, over an app that already works.
//
// The opening is an intro that reveals the app (a TV turning on for New Eridu, one file per theme in splash/intros). By
// default it's the intro of the theme in use, which comes from the game's own theme unless another is picked; Settings,
// General can pick any intro or turn it off ("gm.intro"). An intro from another theme plays in the theme's colours
// (splash/tint.ts) unless that's turned off too. index.html paints the intro's colour before any script runs
// (html[data-splash]).
// Nothing here takes the app's input: the stage lets clicks through and keys and buttons are only listened to. The first
// one also hurries the intro off, from wherever it is. With Interface animations off the colour just fades to the app.
// Work a start sets off by itself waits for `splashOver` (lib/warmup.ts, lib/scan.ts). Owner: SHELL area.
import "./splash.css";
import type { Intro, IntroCtx } from "./types";
import { atOnce, stillOf } from "./draw";
import { introTintOn, readTint } from "./tint";
import { intro as plain } from "./intros/plain";

// each game's intro (script and CSS) loads only when it plays; the plain one is always here, and stands in when one
// fails to load
const INTROS: Record<string, (version: number) => Promise<Intro>> = {
  plain: () => Promise.resolve(plain),
  zzz: () => Promise.all([import("./intros/zzz"), import("./intros/zzz.css")]).then(([m]) => m.intro),
  gi: () => Promise.all([import("./intros/gi"), import("./intros/gi.css")]).then(([m]) => m.intro),
  hsr: () => Promise.all([import("./intros/hsr"), import("./intros/hsr.css")]).then(([m]) => m.intro),
  ww: () => Promise.all([import("./intros/ww"), import("./intros/ww.css")]).then(([m]) => m.intro),
  ef: () => Promise.all([import("./intros/ef"), import("./intros/ef.css")]).then(([m]) => m.intro),
  pp: () => Promise.all([import("./intros/pp"), import("./intros/pp.css")]).then(([m]) => m.intro),
  hi3: () => Promise.all([import("./intros/hi3"), import("./intros/hi3.css")]).then(([m]) => m.intro),
  sp: (version) => Promise.all([version ? import("./intros/sp-fall") : import("./intros/sp"), import("./intros/sp.css")]).then(([m]) => m.intro),
  nte: () => Promise.all([import("./intros/nte"), import("./intros/nte.css")]).then(([m]) => m.intro),
  dot: () => Promise.all([import("./intros/dot"), import("./intros/dot.css")]).then(([m]) => m.intro),
  default: () => Promise.all([import("./intros/default"), import("./intros/default.css")]).then(([m]) => m.intro),
};
/** Games with more than one opening. What the opening throws its dice with picks it, so the first screen before it is always its own. */
const VERSIONS: Record<string, number> = { sp: 2 };
export const versionOf = (id: string, seed: number) => seed % (VERSIONS[id] ?? 1);
const loaded = new Map<string, Promise<Intro>>();
/** The intro named `id` that `seed` picks, loading it the first time. */
export function loadIntro(id: string, seed: number): Promise<Intro> {
  const version = versionOf(id, seed), key = `${id}${version}`;
  let p = loaded.get(key);
  if (!p) {
    p = (INTROS[id] ?? INTROS.plain!)(version).catch((e: unknown) => { loaded.delete(key); console.error("opening screen", e); return plain; });
    loaded.set(key, p);
  }
  return p;
}
/** An intro id as given, else the plain one. */
export const introFor = (id: string | null | undefined) => (id && id in INTROS ? id : "plain");

/** The least an intro is sped up: their own timings (Intro.length) run a quarter longer than they play. */
const RATE = 1.25;
/** The longest an opening takes (ms): a longer one plays that much faster. */
const LONGEST = 1170;
/** Longest an intro may take before the shell takes the screen away itself. */
const MAX_PLAY = 2500;
/** From the first input to the app alone. */
const HURRY = 150;
/** How many moments of an intro are drawn once before it plays, spread over its length. */
const SHOTS = 14;
/** Drawing those takes a quarter of a second on a graphics card that has seen them before. Past this it had shaders to
 *  make, so the rest is looked for more closely. */
const NEW_HERE = 1100;
const FRAME = 1000 / 60;
/** Longest the getting ready may take: past it the intro plays as it is. */
const MAX_READY = 8000;
/** An app that drew something but never said its first page is there gets its opening after this. */
const NO_WORD = 8000;
/** How fast an intro plays (IntroCtx.rate). */
export const introRate = (i: Pick<Intro, "length" | "from">) => Math.max(RATE, ((i.length ?? 0) - (i.from ?? 0)) / LONGEST);

// "gm.intro": "0" off, missing or "theme" the theme's own, else an intro id (index.html reads it too)
const KEY = "gm.intro";
export type IntroPick = "off" | "theme" | string;
export function introPick(): IntroPick {
  let v: string | null = null;
  try { v = localStorage.getItem(KEY); } catch { /* no storage */ }
  return v === "0" ? "off" : v && v in INTROS ? v : "theme";
}
export function setIntroPick(p: IntroPick) {
  try { if (p === "theme") localStorage.removeItem(KEY); else localStorage.setItem(KEY, p === "off" ? "0" : p); } catch { /* no storage */ }
  // the next start's first screen is that opening's (nextStart.ts)
  window.dispatchEvent(new Event("gm-intro"));
}
/** The intro the theme in use has (a custom theme counts as its base; html[data-theme] is the base). */
export const themeIntro = () => introFor(document.documentElement.dataset.theme);
/** The intro that plays now: the one picked, else the theme's. */
const introNow = () => { const p = introPick(); return p === "off" || p === "theme" ? themeIntro() : introFor(p); };
/** The intro the next start plays, or none. */
export const nextOpening = () => (introPick() === "off" ? null : introNow());
/** What an intro draws with now. */
export function lookNow(id: string | null): Pick<IntroCtx, "scheme" | "accent" | "tint" | "u"> {
  const r = document.documentElement, css = getComputedStyle(r);
  return {
    scheme: r.dataset.scheme === "light" ? "light" : "dark",
    accent: css.getPropertyValue("--game-accent").trim() || "#8b7cff",
    u: parseFloat(css.fontSize) / 16,
    // another theme's intro takes this theme's colours (the plain one already has them)
    tint: id && id !== "plain" && id !== themeIntro() && introTintOn() ? readTint() : null,
  };
}

// ── the program around the page ──

interface Around { __gmFirst?: boolean; __TAURI_INTERNALS__?: { invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown> } }
const around = (): Around => (typeof window === "undefined" ? {} : (window as unknown as Around));
/** The program's own first screen is over the page. A page that was loaded again has none. */
const nativeFirst = () => around().__gmFirst === true && (performance.getEntriesByType("navigation")[0] as PerformanceNavigationTiming | undefined)?.type !== "reload";
/** Straight to the program: this script loads before anything else, so it brings no client along. */
const tell = (cmd: string, args?: Record<string, unknown>) => around().__TAURI_INTERNALS__?.invoke(cmd, args).catch(() => undefined) ?? Promise.resolve(undefined);

/** One for each opening, like the pictures (nextStart.ts). */
const seedKey = (id: string | null) => `gm.first.${id ?? "none"}`;
/** What this start's first screen and opening throw their dice with, so the same stars stand in both: as kept with the
 *  picture of it. */
export const startSeed = (() => {
  let kept: string | null = null;
  try { if (nativeFirst()) kept = localStorage.getItem(seedKey(nextOpening())); } catch { /* no storage */ }
  return Number(kept) || Math.floor(Math.random() * 2 ** 31);
})();
export function keepSeed(id: string | null, seed: number) { try { localStorage.setItem(seedKey(id), String(seed)); } catch { /* no storage */ } }
/** The window's size as this start opened it. */
export const opened: [number, number] = typeof innerWidth === "undefined" ? [0, 0] : [innerWidth, innerHeight];

/** The start's steps, for its line in the log (src-tauri start.rs): name and ms since 1970. */
const steps: Array<[string, number]> = [];
const step = (name: string) => { steps.push([name, performance.timeOrigin + performance.now()]); };

// ── is the app there yet ──

const root = () => document.getElementById("root")!;
/** Resolves once the app has drawn something (its error page counts). */
const drawn = new Promise<void>((res) => {
  const app = typeof document === "undefined" ? null : document.getElementById("root");
  if (!app) return;
  const seen = new MutationObserver(() => { seen.disconnect(); res(); });
  seen.observe(app, { childList: true });
});
let ready!: () => void;
const pageThere = new Promise<void>((res) => { ready = res; });
/** The app's first page is drawn, or what went wrong instead: the opening may start. */
export const appReady = () => ready();

let isOver = false;
let over!: () => void;
/** Resolves once the start's opening has ended, or there was none: from then on a wait shows (ui/WaitTip.tsx), and the
 *  work a start sets off by itself begins. */
export const splashOver = new Promise<void>((res) => { over = () => { isOver = true; res(); }; });
export const openingOver = () => isOver;
// a test has no window, so no opening to wait for
if (typeof document === "undefined") over();

const sleep = (ms: number) => new Promise<void>((res) => setTimeout(res, ms));
const reduced = () => document.documentElement.dataset.motion === "reduced";
/** The next frame's time. A window that draws none (minimized) answers anyway, after a while. */
const frame = () => new Promise<number>((res) => {
  const late = setTimeout(() => res(performance.now()), 400);
  requestAnimationFrame((t) => { clearTimeout(late); res(t); });
});
/** Wait until frames come on time again, for `max` ms at most: what was just drawn is on screen and nothing is behind. */
async function calm(max: number) {
  const until = performance.now() + max;
  let good = 0, last = await frame();
  while (good < 3 && performance.now() < until) { const t = await frame(); good = t - last < 27 ? good + 1 : 0; last = t; }
}

/** Since when the first screen has been in the window, on this page's clock: what moves in it goes by that, and the opening goes on from there. */
let firstSince = performance.now();
export const firstUp = () => { firstSince = performance.now(); };

/** The page's own first screen, where the program has none (Linux, a browser, a page loaded again). */
function ownFirst(id: string | null): () => Promise<void> {
  const gone = new AbortController();
  let off: (() => Promise<void>) | undefined;
  void import("./first").then((m) => m.showFirst(id, gone.signal)).then((f) => { off = f; }).catch((e: unknown) => console.warn("first screen", e));
  return async () => { gone.abort(); await off?.(); };
}

/** Whether an earlier start in this window kept a game (index.html painted its look then). */
export const keptGame = () => { try { return !!(localStorage.getItem("gm.game") || localStorage.getItem("gm.onlyGame")); } catch { return true; } };

let started = false;
/** At start, once: the first screen until the app has its first page, then the opening if index.html marked one. */
export function startSplash() {
  if (started) return;
  started = true;
  const id = document.documentElement.dataset.splash;
  // the menu over a game, or an opening turned off where nothing covers the page
  if (!id && !nativeFirst()) { over(); return; }
  step("first script");
  void start(id ? introFor(id) : null).catch((e: unknown) => console.error("opening screen", e)).finally(over);
}

async function start(id: string | null) {
  // on its way while the app loads
  if (id) void loadIntro(id, startSeed);
  const own = nativeFirst() ? null : ownFirst(id);
  if (!own) void tell("first_screen_since").then((ms) => { if (typeof ms === "number") firstSince = ms - performance.timeOrigin; });
  const uncover = async () => { await tell("first_screen_off"); await own?.(); };
  await Promise.race([pageThere, drawn.then(() => sleep(NO_WORD))]);
  step("app drawn");
  // a window nobody can see (minimized, or a quickstart's) gets its opening when it's looked at; nothing waits for it
  if (document.visibilityState === "hidden") {
    over();
    await new Promise<void>((res) => document.addEventListener("visibilitychange", () => res(), { once: true }));
  }
  let opening: Played | null = null;
  if (id) opening = await run(id, false, async () => { step("opening ready"); await uncover(); });
  else { await calm(1500); await uncover(); }
  over();
  const paint = performance.getEntriesByType("paint")[0];
  if (paint) steps.push(["first picture", performance.timeOrigin + paint.startTime]);
  void tell("start_done", { page: { steps, opening } });
}

/** Play the opening over the running app (Settings, "Play it"): the one picked, else the theme's. The button shows its
 *  ring while the intro gets ready. */
export function replaySplash(): void {
  if (showing) return;
  const id = introNow();
  let go!: () => void;
  const up = new Promise<void>((res) => { go = res; });
  void run(id, true, async () => { go(); }).finally(go);
  waitShows(up);
}
let waitShows: (ready: Promise<void>) => void = () => {};
/** What shows that an opening played from Settings is getting ready: boot.tsx gives it the ring on the button. */
export const onReplayWait = (f: typeof waitShows) => { waitShows = f; };

let showing = false;
/** How an opening went, for the log. */
interface Played { id: string; from: number; to: number; frames: number; longest: number; slow: Array<[number, number]>; hurried: boolean }

const tidy = (app: HTMLElement) => { app.getAnimations().forEach((a) => a.cancel()); app.removeAttribute("style"); };

/** Whatever goes wrong, the screen goes away. */
async function run(id: string, replay: boolean, reveal: () => Promise<unknown>): Promise<Played | null> {
  const app = root();
  let shown = false;
  const once = async () => { if (!shown) { shown = true; await reveal(); } };
  showing = true;
  try { return await show(id, replay, app, once); } catch (e) { console.error("opening screen", e); return null; } finally {
    document.querySelectorAll(".splash, .splash-try").forEach((s) => s.remove());
    delete document.documentElement.dataset.splash;
    delete document.documentElement.dataset.splashTint;
    tidy(app);
    showing = false;
    await once();
  }
}

const FOCUSABLE = "button, a[href], input, select, textarea, [tabindex]";
/** What is at a point once the app stands in its place: an intro may hold it a little close, or squeezed to a line. */
function under(app: HTMLElement, x: number, y: number): Element | null {
  app.style.setProperty("transform", "none", "important");
  const el = document.elementFromPoint(x, y);
  app.style.removeProperty("transform");
  return el;
}
/** The press's click goes to `el`, wherever the app was as it was pressed. A press let go outside the window makes no
 *  click, so this ends with the press: soon after it's let go (its click comes at once), or at the next press or key. */
function land(el: Element) {
  const ends = ["pointerdown", "pointercancel", "keydown"];
  const off = () => {
    window.removeEventListener("click", on, true);
    window.removeEventListener("pointerup", soon, true);
    for (const e of ends) window.removeEventListener(e, off, true);
  };
  const soon = () => { setTimeout(off, 100); };
  const on = (e: MouseEvent) => {
    off();
    if (el.contains(e.target as Node) || !el.isConnected) return;
    e.preventDefault(); e.stopImmediatePropagation();
    el.closest<HTMLElement>(FOCUSABLE)?.focus({ preventScroll: true });
    el.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, composed: true, view: window, detail: 1,
      clientX: e.clientX, clientY: e.clientY, ctrlKey: e.ctrlKey, shiftKey: e.shiftKey, altKey: e.altKey, metaKey: e.metaKey }));
  };
  window.addEventListener("click", on, true);
  window.addEventListener("pointerup", soon, true);
  for (const e of ends) window.addEventListener(e, off, true);
}

// ── the stage ──

/** An intro on its stage, held at its first frame until `go`. */
interface Act { stage: HTMLElement; playing: Promise<void>; signal: AbortSignal; stop: () => void; speed: number; from: number; moving: () => Animation[]; at: (t: number) => void; go: () => void }

/** Put `intro` on a stage in `host`, revealing `app`, and hold it where it starts. */
function setStage(id: string, intro: Intro, look: ReturnType<typeof lookNow>, seed: number, host: HTMLElement, app: HTMLElement, there: Promise<void>, since: () => number): Act {
  const ac = new AbortController(), { signal } = ac, { tint } = look;
  const stage = document.createElement("div");
  stage.className = "splash";
  stage.dataset.intro = id;
  stage.setAttribute("aria-hidden", "true");
  if (tint) {
    stage.dataset.tint = tint.light ? "light" : "dark";
    stage.style.setProperty("--splash-bg", tint.bg);
    stage.style.setProperty("--splash-ink", tint.ink);
    stage.style.setProperty("--splash-mark", tint.mark);
  } else {
    if (intro.bg) stage.style.setProperty("--splash-bg", intro.bg);
    if (intro.ink) stage.style.setProperty("--splash-ink", intro.ink);
  }
  host.append(stage);
  const from = intro.from ?? 0, speed = introRate(intro);
  const moving = () => [...stage.getAnimations({ subtree: true }), ...app.getAnimations()];
  // the clock of what an intro draws itself: an animation of nothing, so it starts, stops and speeds up with the others
  let clock: Animation | null = null;
  const ctx: IntroCtx = { stage, app, ...look, seed, signal, now: () => Number(clock?.currentTime ?? from), waited: () => Math.max(0, performance.now() - since()) / 1000, drawn: there };
  const act: Act = { stage, playing: Promise.resolve(), signal, stop: () => ac.abort(), speed, from, moving, at: () => {}, go: () => {} };
  // a plain fade starts as it is called. With animations off it's the first screen's picture that fades
  if (reduced() || id === "plain") {
    const still = intro.first?.({ W: innerWidth, H: innerHeight, ...look, seed });
    if (still) stage.append(atOnce(stillOf(still, innerWidth, innerHeight, devicePixelRatio || 1, true)).all);
    act.go = () => { act.playing = plain.play(ctx); };
    return act;
  }
  intro.build?.(ctx);
  // what already moves on the stage by itself (a twinkle) isn't on the intro's timeline
  const still = new Set(moving());
  clock = stage.animate([], { duration: 600_000 });
  act.playing = intro.play(ctx);
  const mine = () => moving().filter((a) => !still.has(a));
  act.at = (t) => { for (const a of mine()) { a.pause(); a.currentTime = t; } };
  act.go = () => { for (const a of mine()) { a.playbackRate = speed; a.play(); } };
  act.at(from);
  return act;
}

/** What was drawn once already in this window: an intro in one look and size needs it only the first time. */
const tried = new Set<string>();

/** Draw an intro's moments once, unseen, so every shader, picture and font it needs is there when it plays. At the start
 *  that happens under the first screen, with the app itself; later nearly see-through, with a stand-in for the app. */
async function rehearse(id: string, intro: Intro, look: ReturnType<typeof lookNow>, seed: number, app: HTMLElement | null) {
  let host = document.body, on = app;
  if (!on) {
    host = document.createElement("div");
    host.className = "splash-try";
    host.setAttribute("aria-hidden", "true");
    on = document.createElement("div");
    on.className = "splash-try-app";
    on.append(...["gachamod", "", ""].map((words) => { const e = document.createElement("p"); e.textContent = words; return e; }));
    host.append(on);
    document.body.append(host);
  }
  const act = setStage(id, intro, look, seed, host, on, Promise.resolve(), () => performance.now());
  act.playing.catch(() => {});
  const until = performance.now() + MAX_READY, end = intro.length ?? 0;
  const shoot = async (t: number) => { act.at(t); await frame(); };
  await calm(1500);
  const t0 = performance.now();
  for (let i = 0; i <= SHOTS && performance.now() < until; i++) await shoot(act.from + ((end - act.from) * i) / SHOTS);
  await calm(Math.max(0, until - performance.now()));
  // new to this graphics card: every frame it will play, as some of its turns last a frame or two, and a blur takes another
  // shader for each few sizes it passes through
  if (performance.now() - t0 > NEW_HERE) {
    for (let t = act.from; t < end && performance.now() < until; t += FRAME * act.speed) await shoot(t);
    await calm(Math.max(0, until - performance.now()));
  }
  act.stop();
  act.moving().forEach((a) => a.cancel());
  act.stage.remove();
  if (app) tidy(app); else host.remove();
}

async function show(id: string, replay: boolean, app: HTMLElement, reveal: () => Promise<void>): Promise<Played | null> {
  const r = document.documentElement, seed = replay ? Math.floor(Math.random() * 2 ** 31) : startSeed, version = versionOf(id, seed);
  // index.html's colour covers the window while the intro loads
  const intro = await loadIntro(id, seed);
  // a window nobody can see (minimized, or started in the background) skips the show
  if (document.visibilityState === "hidden") return null;
  const look = lookNow(id), { tint } = look;
  const same = [id, version, look.scheme, tint ? `${tint.bg}${tint.ink}${tint.mark}` : "", innerWidth, innerHeight, devicePixelRatio].join("|");
  if (!reduced() && id !== "plain" && !tried.has(same)) { await rehearse(id, intro, look, seed, replay ? null : app); tried.add(same); }
  // the words it writes are in their font
  await Promise.race([document.fonts?.ready, sleep(800)]);

  const began = performance.now(), act = setStage(id, intro, look, seed, document.body, app, Promise.resolve(), () => (replay ? began : firstSince));
  const { stage, signal, moving } = act;
  r.dataset.splash = "play";
  // its first frame is on screen before what covers it goes
  await frame();
  await calm(600);
  await reveal();
  // it stays there, for work/build/start/first-check.mjs
  if (import.meta.env.DEV && new URLSearchParams(location.search).has("hold")) await new Promise(() => {});

  let speed = act.speed;
  const leaving = new Set<Animation>();
  // everything on the stage and the app's own reveal run at the intro's speed, animations added later too
  const speedUp = () => { for (const a of moving()) if (a.playbackRate !== speed && !leaving.has(a)) a.playbackRate = speed; };
  act.go();
  speedUp();

  // the first input goes to the app like any other, and takes the intro off: it runs on, faster, as the stage fades,
  // and the app goes the rest of the way to its place from where it is
  let gone!: () => void;
  const off = new Promise<void>((res) => { gone = res; });
  let hurried = false;
  const hurry = () => {
    if (hurried) return;
    hurried = true;
    speed *= 3;
    speedUp();
    const { transform, transformOrigin, filter, opacity } = getComputedStyle(app);
    const how: KeyframeAnimationOptions = { duration: HURRY, easing: "ease-out", fill: "forwards" };
    leaving.add(app.animate([{ transform, transformOrigin, filter, opacity }, { transform: "none", transformOrigin, filter: "none", opacity: 1 }], how));
    const fade = stage.animate([{ opacity: getComputedStyle(stage).opacity }, { opacity: 0 }], how);
    leaving.add(fade);
    // a window that draws no frames never finishes the fade, so it ends on a timer too
    void Promise.race([fade.finished.catch(() => {}), sleep(HURRY * 2)]).then(gone);
  };
  window.addEventListener("keydown", (e) => { if (!/^(Shift|Control|Alt|Meta)$/.test(e.key)) hurry(); }, { capture: true, signal });
  window.addEventListener("wheel", hurry, { capture: true, passive: true, signal });
  window.addEventListener("pointerdown", (e) => {
    const el = e.button === 0 && !hurried ? under(app, e.clientX, e.clientY) : null;
    if (el && el !== e.target) land(el);
    hurry();
  }, { capture: true, signal });
  // controller: any button that wasn't down at the start
  const pads = () => (navigator.getGamepads?.() ?? []).filter((p): p is Gamepad => !!p);
  const pressed = () => pads().flatMap((p) => p.buttons.flatMap((b, i) => (b.pressed ? [`${p.index}:${i}`] : [])));
  let held = new Set(pressed());
  // how its frames came
  const t0 = performance.now(), times: number[] = [];
  const tick = () => {
    if (signal.aborted) return;
    times.push(performance.now() - t0);
    const now = pressed();
    if (now.some((k) => !held.has(k))) hurry();
    held = new Set(now);
    speedUp();
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);

  try {
    // once hurried, only the fade ends it: the intro's own pieces may be done before
    // (cut at its time limit on a slow PC, its pieces end with an AbortError, which is no fault)
    const played = act.playing.catch((e: unknown) => { if ((e as Error)?.name !== "AbortError") console.error("opening screen", e); }).then(() => (hurried ? off : undefined));
    await Promise.race([played, off, sleep(MAX_PLAY)]);
  } finally { act.stop(); }
  const gaps = times.map((t, i): [number, number] => [t - (times[i - 1] ?? 0), times[i - 1] ?? 0]);
  const wall = performance.timeOrigin + t0;
  return { id: version ? `${id} ${version + 1}` : id, from: wall, to: performance.timeOrigin + performance.now(), frames: times.length, longest: gaps.reduce((m, [g]) => Math.max(m, g), 0), slow: gaps.filter(([g]) => g > 34), hurried };
}

if (import.meta.env.DEV && typeof window !== "undefined") (window as unknown as { gmSplash: (id?: string) => void }).gmSplash = (id) => { if (!showing) void run(id ? introFor(id) : introNow(), true, async () => {}); };
