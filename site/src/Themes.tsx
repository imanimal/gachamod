import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from "react";
import Capsule from "./Capsule";
import { LOOKS, PICKS, type Look } from "./games";
import { onArrival } from "./arrive";
import { runOver, standBy } from "./flow";
import { icons, reducedMotion, shot } from "./pictures";
import { sketchAgain } from "./streaks";
import { tie } from "./tie";
import Title from "./Title";
import { THEME_LINE } from "./words";

const EACH = 5000; // how long a game shows
const CALM = 600; // the least time between two windows: quick picks through light and dark ones would flicker (WCAG 2.3.1)
const HOLD = 40000; // how long the one you picked stays before the show goes on
/** The games with a theme of their own, and gachamod's own for the others last. */
const step = (l: Look, by: number) => PICKS[(PICKS.indexOf(l) + by + PICKS.length) % PICKS.length];
// the window's width on the page (styles.css, .win)
const SIZES = "(min-width: 900px) and (min-height: 540px) min(73vw, calc((100vh - 118px) * 1.6)), (min-width: 760px) calc(100vw - 48px), 680px";

/** The app's window in every game's theme. It starts with Genshin and goes through the games by itself; the button of the
 *  one that's showing fills up until the next one's turn. A pick (click, arrow keys, swipe) stays for a good while. The
 *  show waits while you point at the window, have the keyboard on the buttons or pressed Pause, and does nothing off
 *  screen, in a hidden tab or with reduced motion.
 *  `open`: the page has come in, so pictures may load. `here`: this screen is the one in view. `onShow`: a look came on,
 *  by itself or picked. */
export default function Themes({ picked, open, here, still, onPick, onShow }: {
  picked: Look | null; open: boolean; here: boolean; still: boolean; onPick: (l: Look) => void; onShow: (l: Look) => void;
}) {
  const [on, setOn] = useState<Look>(picked ?? LOOKS[0]);
  const [held, setHeld] = useState(!!picked);
  const [stopped, setStopped] = useState(false);
  const [pointed, setPointed] = useState(false); // the pointer on the window, or the keyboard on the buttons
  const [awake, setAwake] = useState(() => !document.hidden);
  // The windows on the page, the ones that have shown (the last one is on top), and how the picked one's picture is doing.
  // A button answers at once; its window comes over the last one when its picture is ready.
  const [loaded, setLoaded] = useState<Look[]>([]);
  const [shown, setShown] = useState<Look[]>([]);
  const [state, setState] = useState<"" | "late" | "lost">("");
  const bar = useRef<HTMLElement>(null);
  const turn = useRef<Animation | null>(null);
  const win = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const press = useRef<{ x: number; y: number } | null>(null);
  const [coming, setComing] = useState<Look | null>(null); // picked in the hero: the metal brings it when this screen is reached
  const poured = useRef<Look | null>(null); // the one it brought
  const [ringed, setRinged] = useState<Look | null>(null); // the last one that came on completely
  const changed = useRef(-CALM), turned = useRef(0); // when the window last changed, and when a held key last moved on
  const now = useRef(on);
  now.current = on;

  const show = (l: Look, by: "you" | "itself") => { setOn(l); setHeld(by === "you"); if (by === "you") onPick(l); };
  const go = (by: number) => show(step(now.current, by), "you");
  /** A held key goes on at the pace the windows change at. */
  const tooSoon = (repeats: boolean) => { const t = performance.now(); if (repeats && t - turned.current < CALM) return true; turned.current = t; return false; };
  // picked somewhere else (the icons in the hero)
  useEffect(() => { setComing(picked && picked !== now.current ? picked : null); }, [picked]);
  useEffect(() => {
    if (!coming) return;
    const l = coming, w = win.current!, screen = w.closest<HTMLElement>(".screen")!;
    let gone = false;
    screen.classList.add("poured-on"); // the window is in its place when it arrives (Pour.tsx)
    standBy(screen);
    const pour = () => {
      const pic = picture(l);
      if (gone || !pic) return;
      Object.assign(pic.style, { opacity: "1", zIndex: "8" });
      const run = reducedMotion() ? null : runOver(w, l.lid, (y) => { pic.style.clipPath = `inset(0 0 ${Math.max(0, w.clientHeight - y)}px 0)`; });
      const before = now.current;
      poured.current = l;
      setOn(l); setHeld(true); setComing(null);
      void (run ?? pic.animate({ opacity: [0, 1] }, { duration: 400 }).finished).then((all) => {
        Object.assign(pic.style, { opacity: "", clipPath: "" });
        if (all) { changed.current = performance.now(); alone(l); return; }
        // called off, somebody only passed by: it comes when they really do
        poured.current = null;
        setShown((s) => s.filter((x) => x !== l)); setOn(before); setHeld(held); setComing(l);
      });
    };
    const stop = onArrival(w, () => { void Promise.resolve(picture(l)?.decode()).then(pour, () => { if (!gone) { setOn(l); setHeld(true); setComing(null); } }); });
    return () => { gone = true; stop(); };
  }, [coming]); // eslint-disable-line react-hooks/exhaustive-deps
  /** It covers the window now: the ones under it can go. One that came over it meanwhile is still spreading, and needs it there. */
  const alone = (l: Look) => { setShown((s) => s.slice(Math.max(0, s.indexOf(l)))); setRinged(l); };

  const top = shown.at(-1), ready = top === on || state === "lost";
  useEffect(() => sketchAgain(win.current), [top]);
  // the page takes the look on together with the window
  const worn = coming ?? (ready || !top ? on : top);
  useEffect(() => { if (here) onShow(worn); }, [here, worn, onShow]);
  const want = (l: Look) => setLoaded((s) => (s.includes(l) ? s : [...s, l]));
  const picture = (l: Look) => win.current?.querySelector<HTMLImageElement>(`img[data-game="${l.id}"]`);
  useEffect(() => setState(""), [on]);
  useEffect(() => { if (open || here) want(on); }, [on, open, here]);
  useEffect(() => { if (coming) want(coming); }, [coming]);
  useEffect(() => {
    if (top === on || !loaded.includes(on)) return;
    let gone = false;
    const wait = setTimeout(() => setState("late"), 120);
    // decoded before it shows, so nothing flashes
    picture(on)!.decode().then(() => new Promise((r) => setTimeout(r, changed.current + CALM - performance.now()))).then(() => { if (!gone) { changed.current = performance.now(); setShown((s) => [...s.filter((l) => l !== on), on]); setState(""); } }, () => {
      // it goes on without a picture that can't be loaded, and tries it again next time
      if (!gone) { setState("lost"); setLoaded((s) => s.filter((l) => l !== on)); }
    }).finally(() => clearTimeout(wait));
    return () => { gone = true; clearTimeout(wait); };
  }, [on, top, loaded.includes(on)]); // eslint-disable-line react-hooks/exhaustive-deps
  // the next one is made ready while this one shows
  useEffect(() => { if (here && ready) want(step(on, 1)); }, [here, ready, on]);
  useEffect(() => { const l = step(on, 1); if (here && ready && loaded.includes(l)) picture(l)?.decode().catch(() => {}); }, [here, ready, on, loaded]);
  // the new window spreads over the last one from its button
  useLayoutEffect(() => {
    const l = shown.at(-1);
    if (l && l === poured.current) { poured.current = null; return; } // (the metal does that itself)
    if (shown.length < 2 || reducedMotion()) { setRinged(l ?? null); return; }
    const w = win.current!.getBoundingClientRect(), b = list.current!.querySelector(".on")!.getBoundingClientRect();
    const at = (x: number, most: number) => `${Math.round(Math.max(0, Math.min(most, x)))}px`;
    const from = `${at(b.left + b.width / 2 - w.left, w.width)} ${at(b.top + b.height / 2 - w.top, w.height)}`;
    const a = picture(l!)!.animate({ clipPath: [`circle(0 at ${from})`, `circle(150% at ${from})`] }, { duration: 1050, easing: "cubic-bezier(.45, 0, .1, 1)" });
    a.onfinish = () => alone(l!);
  }, [top]); // eslint-disable-line react-hooks/exhaustive-deps

  // The bar in the button is the clock: when it's full it's the next one's turn.
  useEffect(() => {
    if (still) return;
    const a = bar.current!.animate([{ transform: "scaleX(0)" }, { transform: "scaleX(1)" }], { duration: held ? HOLD : EACH, fill: "both" });
    a.pause();
    a.onfinish = () => show(step(on, 1), "itself");
    turn.current = a;
    return () => a.cancel();
  }, [on, held, still]); // eslint-disable-line react-hooks/exhaustive-deps
  const runs = here && awake && ready && !stopped && !pointed && !still;
  useEffect(() => { if (runs) turn.current?.play(); else turn.current?.pause(); }, [runs, on, held]);

  useEffect(() => {
    const onTab = () => setAwake(!document.hidden);
    document.addEventListener("visibilitychange", onTab);
    return () => document.removeEventListener("visibilitychange", onTab);
  }, []);
  // two fingers sideways on a touchpad: one game a swipe
  useEffect(() => {
    const screen = win.current!.closest<HTMLElement>(".screen")!;
    let last = 0, far = 0, used = false;
    const wheel = (e: WheelEvent) => {
      if (e.ctrlKey || Math.abs(e.deltaX) <= Math.abs(e.deltaY)) return;
      e.preventDefault();
      if (e.timeStamp - last > 160) { far = 0; used = false; }
      last = e.timeStamp;
      far += e.deltaX;
      if (used || Math.abs(far) < 40) return;
      used = true;
      go(far > 0 ? 1 : -1);
    };
    screen.addEventListener("wheel", wheel, { passive: false });
    return () => screen.removeEventListener("wheel", wheel);
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  // left and right change the game while this screen is in view
  useEffect(() => {
    if (!here) return;
    const key = (e: globalThis.KeyboardEvent) => {
      if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return;
      if ((e.target as Element).closest?.("input, textarea, select, [contenteditable]")) return;
      e.preventDefault();
      if (tooSoon(e.repeat)) return;
      go(e.key === "ArrowRight" ? 1 : -1);
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, [here]); // eslint-disable-line react-hooks/exhaustive-deps
  // on the buttons themselves every arrow key does, as in any list of choices
  const listKey = (e: KeyboardEvent) => {
    const by = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    if (!by || !(e.target as Element).matches(":focus-visible")) return;
    e.preventDefault();
    if (tooSoon(e.repeat)) return;
    const l = step(on, by);
    show(l, "you");
    list.current!.querySelector<HTMLElement>(`[data-game="${l.id}"]`)?.focus();
  };

  // Pointing at the window is a pointer that moves there, not a page that scrolled under a resting one.
  const pointing = (e: PointerEvent) => { if (e.pointerType === "mouse" && (e.movementX || e.movementY)) setPointed(true); };
  const down = (e: PointerEvent) => { press.current = { x: e.clientX, y: e.clientY }; };
  const up = (e: PointerEvent) => {
    const from = press.current;
    press.current = null;
    if (!from) return;
    const dx = e.clientX - from.x, dy = e.clientY - from.y;
    if (Math.abs(dx) > 40 && Math.abs(dx) > Math.abs(dy) * 1.5) go(dx < 0 ? 1 : -1);
  };

  return (
    <div className="themes">
      <div className="themes-text" data-float="1">
        <Title id="themes-title" lines="Themes" />
        <p className="line" data-rise style={{ "--i": 5 } as CSSProperties}>{tie(THEME_LINE)}</p>
      </div>
      <div className="themes-pick" data-float="1">
        <div ref={list} className="looks" role="radiogroup" aria-label="Pick your game" onKeyDown={listKey}
          onFocus={(e) => { if (e.target.matches(":focus-visible")) setPointed(true); }} onBlur={() => setPointed(false)}>
          {PICKS.map((l, i) => (
            <span key={l.id} data-drop style={{ "--i": 5 + i * 0.7 } as CSSProperties}>
              <button type="button" role="radio" aria-checked={l === on} tabIndex={l === on ? 0 : -1} data-game={l.id} title={l.name}
                className={`look${l === on ? ` on ${state}` : ""}`} style={{ "--lid": l.lid, "--accent": l.accent } as CSSProperties}
                onClick={() => show(l, "you")} onPointerEnter={() => want(l)}>
                <span className="look-icon">{l.id === "default" ? <Capsule size={24} /> : <img src={icons[l.id]} alt="" width={36} height={36} decoding="async" draggable={false} />}</span>
                <span className="look-name">{l.name}</span>
                <span className="look-bar" aria-hidden="true"><i ref={l === on ? bar : undefined} /></span>
              </button>
            </span>
          ))}
        </div>
        <div className="themes-foot" data-rise style={{ "--i": 11 } as CSSProperties}>
          {!still && <button type="button" className="icon-btn pause" onClick={() => setStopped((s) => !s)} aria-label={stopped ? "Play" : "Pause"} title={stopped ? "Go through the games" : "Stay on this one"}>
            <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true"><path fill="currentColor" d={stopped ? "M4.5 2.6v10.8a.8.8 0 0 0 1.2.7l8.6-5.4a.8.8 0 0 0 0-1.4L5.7 1.9a.8.8 0 0 0-1.2.7Z" : "M4 2h2.6v12H4zM9.4 2H12v12H9.4z"} /></svg>
          </button>}
          <p className="themes-note" role="status">{state === "lost" && "That picture didn't load."}</p>
        </div>
      </div>
      <div ref={win} className="win" data-float="2" onPointerMove={pointing} onPointerLeave={() => { setPointed(false); press.current = null; }}
        onPointerDown={down} onPointerUp={up} onPointerCancel={() => { press.current = null; }}>
        {loaded.map((l) => (
          <img key={l.id} data-game={l.id} width={1280} height={800} decoding="async" draggable={false} sizes={SIZES}
            className={shown.includes(l) ? undefined : "waits"} style={{ zIndex: shown.indexOf(l) }}
            srcSet={`${shot(`win-${l.id}-1280`)} 1280w, ${shot(`win-${l.id}-2400`)} 2400w`}
            alt={l === top ? `gachamod's Home on ${l.id === "default" ? "gachamod's own theme" : l.name}: Play, your profiles, and mods from GameBanana` : ""} />
        ))}
        {held && picked === on && ringed === on && <i className="ring" style={{ "--lid": on.lid } as CSSProperties} aria-hidden="true" />}
      </div>
    </div>
  );
}
