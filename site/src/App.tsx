import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { arrive, arriveOnSight, watch } from "./arrive";
import Background from "./Background";
import { CapsuleShapes } from "./Capsule";
import { End, Footer } from "./End";
import { wears } from "./Features";
import { prepareFlow } from "./flow";
import { DEFAULT_LOOK, linkedLook, lookOf, type Look } from "./games";
import Hero from "./Hero";
import { wear } from "./look";
import Nav from "./Nav";
import Out from "./Out";
import { icons, reducedMotion } from "./pictures";
import { useRelease } from "./release";
import { glideTo, hideBar, keepPlace, opensBelow, rememberPlace, startFloating, startScroll } from "./scroll";
import { watchSelection } from "./select";
import Story from "./Story";
import { keepSketches, prepareStreaks, sketchAgain } from "./streaks";
import Themes from "./Themes";
import { BIG_CARDS, KOFI, SMALL_CARDS } from "./words";

const storage = {
  get(k: string) { try { return localStorage.getItem(k); } catch { return null; } },
  set(k: string, v: string) { try { localStorage.setItem(k, v); } catch { /* private window: the choice lasts this visit */ } },
};

// (not tried out here: making a WebGL context takes a while, and the ones the page uses say when they can't be made)
const hasWebGL = () => typeof WebGL2RenderingContext !== "undefined";

// The screens with a card on them wear its game (Features.tsx); on one with two cards, the wider one's.
const CARD_ON: Record<string, (typeof BIG_CARDS)[number]> = Object.fromEntries([
  ...BIG_CARDS.map((c, i) => [i ? c.id : "features", c]), ["switching", BIG_CARDS[3]], ["more", SMALL_CARDS[0]], ["more-keys", SMALL_CARDS[3]],
]);

export default function App() {
  const reduced = useMemo(reducedMotion, []);
  const [canDraw, setCanDraw] = useState(hasWebGL);
  const [fx, setFx] = useState(() => { const s = storage.get("fx"); return s ? s === "on" : !reduced; });
  const live = fx && canDraw;
  // The mercury pour plays once, on a page opened at the top with effects on.
  const intro = useMemo(() => live && !reduced && !location.hash && !opensBelow, []); // eslint-disable-line react-hooks/exhaustive-deps
  // ?game=zzz opens the page in that game's look, for links from its GameBanana page
  const [picked, setPicked] = useState<Look | null>(() => linkedLook(new URLSearchParams(location.search).get("game")));
  const [show, setShow] = useState(false); // the theme screen is in view
  const [downloading, setDownloading] = useState(false);
  const rel = useRelease();

  // What the page wears: the game you picked. Without one, a card's game on its screen, and elsewhere gachamod's own look
  // until the theme screen has shown another. On the theme screen it's whatever is showing there.
  const shown = useRef(DEFAULT_LOOK), at = useRef("top"), mine = useRef(picked);
  const dress = useCallback(() => {
    const id = at.current, p = mine.current;
    if (id !== "themes") wear(CARD_ON[id] ? lookOf(wears(CARD_ON[id], p)) : p ?? shown.current);
    document.documentElement.classList.toggle("deep", id !== "top" && id !== "themes");
  }, []);
  useEffect(() => { mine.current = picked; dress(); }, [picked, dress]);
  const onShow = useCallback((l: Look) => { shown.current = l; wear(l); }, []);
  const pick = useCallback((l: Look | null) => { shown.current = l ?? DEFAULT_LOOK; setPicked(l); }, []);
  // The screen that crosses the middle of the window is the one in view. Going from one to the next renders nothing but the
  // theme screen, when it comes and goes.
  useEffect(() => watch(document.querySelectorAll("[data-screen]"), (e) => {
    if (!e.isIntersecting) return;
    at.current = e.target.id;
    dress();
    setShow(e.target.id === "themes");
  }, { rootMargin: "-50% 0px" }), [dress]);

  // The page opens on the logo alone (html.opening, set in main.tsx). The rest comes in on the beat the lid pops: the
  // background blooms, the headline rises, the buttons and the games drop in, then the nav. While the ball loads or pours
  // nothing else shows, however long that takes: only a ball that can't be drawn at all is skipped (Guard, onFail in
  // Mark.tsx). Without the pour the page opens once it has painted.
  const [opened, setOpened] = useState(false);
  const [settled, setSettled] = useState(false); // everything has come in
  const open = useCallback(() => setOpened(true), []);
  const noBall = useCallback(() => { setCanDraw(false); setOpened(true); }, []);
  useEffect(() => {
    if (intro) return;
    let id = requestAnimationFrame(() => { id = requestAnimationFrame(open); });
    return () => cancelAnimationFrame(id);
  }, [intro, open]);
  useEffect(() => {
    if (!opened) return;
    const on = document.documentElement.classList;
    on.remove("opening");
    arrive(document.getElementById("top")!, 2600);
    const id = setTimeout(() => { on.remove("arriving"); setSettled(true); }, 2600);
    return () => clearTimeout(id);
  }, [opened]);

  // A refresh opens on the screen you were on (scroll.ts); a new visit opens at the top. A link from elsewhere to a part
  // of the page opens there once, and the address loses the # so a refresh doesn't jump back to it.
  useEffect(() => {
    const el = document.getElementById(location.hash.slice(1));
    if (el instanceof HTMLDetailsElement) el.open = true;
    (el?.closest(".screen") ?? el)?.scrollIntoView({ behavior: "instant" });
    const keep = el ? undefined : keepPlace();
    if (location.hash) history.replaceState(null, "", location.pathname + location.search);
    const onClick = (e: MouseEvent) => {
      if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
      const a = (e.target as Element | null)?.closest?.("a[href^='#']");
      const target = a ? document.getElementById(a.getAttribute("href")!.slice(1)) : null;
      if (!target) return;
      e.preventDefault();
      if (target instanceof HTMLDetailsElement) target.open = true;
      glideTo(target);
    };
    document.addEventListener("click", onClick);
    return () => { document.removeEventListener("click", onClick); keep?.(); };
  }, []);
  useEffect(() => { if (live && !reduced) prepareFlow(); }, [live, reduced]);
  // the sketches for the streaks: once the page has come in, and again after a pick
  useEffect(() => { if (reduced) return; prepareStreaks(); return keepSketches(); }, [reduced]);
  useEffect(() => { if (!settled) return; const id = setTimeout(() => sketchAgain(), 1500); return () => clearTimeout(id); }, [settled, picked]);
  // where the page moves itself you can be anywhere in half a second, so every card's picture is fetched once the opening is over
  useEffect(() => { if (settled && document.documentElement.classList.contains("steered")) document.querySelectorAll<HTMLImageElement>(".crop img").forEach((i) => { i.loading = "eager"; }); }, [settled]);
  useEffect(rememberPlace, []);
  useEffect(hideBar, []);
  useEffect(arriveOnSight, []);
  useEffect(startScroll, []);
  useEffect(watchSelection, []);
  // the floating layers are an effect the nav's switch turns off, like the background and the liquid metal
  useEffect(() => (fx ? startFloating() : undefined), [fx]);

  const toggleFx = useCallback(() => setFx((v) => { storage.set("fx", v ? "off" : "on"); return !v; }), []);
  const onDownload = useCallback(() => setDownloading(true), []);

  return (
    <>
      <CapsuleShapes />
      {/* A small piece of the surfaces further down, painted out of sight while the page loads. The first time a browser paints
          one it stops for up to a quarter of a second, and that shouldn't be in the middle of a scroll. */}
      {!opened && <div className="first" aria-hidden="true"><div className="compare" /><div className="fcard"><div className="crop"><img src={icons.gi} alt="" /></div></div><div className="crop"><img src={icons.gi} alt="" /></div></div>}
      <a className="skip" href="#features">Skip to the features</a>

      <Nav live={live} fx={fx} onFx={canDraw ? toggleFx : undefined} onDownload={onDownload} />

      <main>
        <div className="run">
          <div className={live ? "run-bg" : "run-bg stage"} aria-hidden="true">
            {live && <div className="bg-in"><Background onFail={noBall} /></div>}
            <div className="scrim" />
            <div className="dim" />
          </div>
          <Hero sizeMb={rel.sizeMb} picked={picked} onPick={pick} live={live} intro={intro} onOpen={open} onFail={noBall} onDownload={onDownload} />
          <section className="screen" id="themes" data-screen data-reveal aria-labelledby="themes-title">
            <Themes picked={picked} open={settled} here={show} still={reduced} onPick={pick} onShow={onShow} />
          </section>
          <Story picked={picked} still={!fx} live={live} rel={rel} onDownload={onDownload} />
        </div>
        <End />
      </main>
      <Footer onDownload={onDownload} />

      {downloading && (
        <aside className="dl-toast" role="status">
          <button type="button" className="icon-btn close" onClick={() => setDownloading(false)} title="Close" aria-label="Close">×</button>
          <b>Downloading gachamod</b>
          <p>If Windows blocks the installer, click More info, then Run anyway.</p>
          <p className="hint">Help, I&apos;m poor! <Out href={KOFI}>Ko-fi</Out></p>
        </aside>
      )}
    </>
  );
}
