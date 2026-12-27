// The banner at the top of Browse's main listing (GbBrowser, not while searching or filtering): mods trending on
// GameBanana, then the mod of the day, one wide slide at a time (bannerPicks.ts has the sources). It goes on to the next
// slide by itself, and the thumbnail of the one showing fills up until then. That stops while the player looks closer (the
// pointer or the focus is in it, a drag), while the banner is off screen, behind a window or out of sight, and with less motion
// set. The wheel scrolls the page over it like anywhere else. The big arrows on its sides and the arrow keys
// go round from the last slide to the first and back, a thumbnail under it goes straight to its slide, and a mouse
// drag or a touch swipe turns one slide and comes to rest on it. Enter or a click opens a slide's mod page, I (X on a
// controller) runs its main button, right-click gives the mod menu with Hide banner before Not interested. Not interested turns
// the banner off, with Undo and a link to the switch that brings it back (Settings, GameBanana, Browse; Browse's
// Filters has it too). When GameBanana doesn't send the trending mods and nothing kept can show, a line says so with
// Try again. Owner: BROWSE area.
import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type FocusEvent, type KeyboardEvent, type MouseEvent, type RefObject } from "react";
import type { GameId } from "../../lib/api";
import { imageAt, type GbCard } from "../../lib/gamebanana";
import { useCreators, useHiddenMods, type NsfwMode } from "../../lib/prefs";
import { useAdult } from "../../lib/adult";
import { glideTarget, glideTo } from "../../lib/smoothScroll";
import { placeText, settingPlace } from "../../lib/where";
import { Button, Waiting, behindLayer, formatCount } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { CategoryLink, CharLink, CreatorLink } from "../../ui/Links";
import { LazyImg } from "../../ui/LazyImg";
import { menuFor, menuHandler, type MenuEntry } from "../../ui/ContextMenu";
import { bannerPref, useBannerSlides, type BannerContext, type BannerSlide } from "./bannerPicks";
import { useQueueItem } from "./cardQueue";
import { quickAction } from "./quickAction";
import { useSteady } from "./steady";
import { openGbMod, useLibIndex, type LibIndex } from "./state";
import { t, tn } from "../../lib/i18n";
import { stillBusy } from "../../lib/clickWait";
import "./banner.css";

/** `onRetry`: Try again was pressed, for the list below, which most likely failed with it. */
export function Banner({ game, gbId, onRetry }: { game: GameId; gbId: number; onRetry?: () => void }) {
  const on = bannerPref.use();
  const view = useAdult();
  const creators = useCreators();
  const hidden = useHiddenMods();
  const lib = useLibIndex(game);
  const blocked = useMemo(() => Object.values(creators).filter((c) => c.blocked).map((c) => c.id), [creators]);
  // `view` changes with the settings and as mods' ratings come in: that only picks the slides again, it never loads
  // them again (bannerPicks.ts)
  const ctx = useMemo<BannerContext>(() => ({
    game, gbId, view,
    shown: (c: GbCard) => !(c.submitter && blocked.includes(c.submitter.id)) && !hidden.includes(c.id) && view(c) !== "hide",
    installed: (id: number) => lib.byMod.has(id),
  }), [game, gbId, view, blocked, hidden, lib]);
  const { slides, error, retry } = useBannerSlides(on, ctx);
  if (!on) return null;
  if (error) {
    return (
      <div className="gb-banner-fail" role="status">
        <Icon name="warn" />
        <span className="gb-banner-fail-t"><strong>{t("Couldn't get the trending mods")}</strong><span className="hint">{error}</span></span>
        <Button size="sm" icon="refresh" onClick={() => { retry(); onRetry?.(); }}>{t("Try again")}</Button>
        <Button size="sm" variant="ghost" icon="hide" title={hideTip()} onClick={hideBanner}>{t("Not interested")}</Button>
      </div>
    );
  }
  if (!slides) {
    return (
      <Waiting className="gb-banner-wait" what={t("Asking GameBanana for trending mods")}>
        <span className="gb-banner-skel skel" aria-hidden="true" />
      </Waiting>
    );
  }
  if (!slides.length) return null;
  return <Slides game={game} slides={slides} lib={lib} view={view} />;
}

const keepFocus = (e: MouseEvent) => e.preventDefault();

/** Not interested: the banner goes, with Undo, and the toast links to the switch that brings it back. */
const bannerPlace = () => settingPlace("set-browse-banner");
const hideBanner = () => { void bannerPref.set(false, t("Hid the Browse banner"), true, undefined, bannerPlace()); };
const hideTip = () => t("Hide the banner. Turn it back on in {place}", { place: placeText(bannerPlace()) });

/** Where slide `i` starts in the track (the last one may start past the end of the scroll). Measured to the fraction
 *  of a pixel: offsetLeft rounds, and a slide that rests a fraction past the track's edge loses its left border. */
const leftOf = (el: HTMLElement, i: number) => {
  const x = (el.children[i] as HTMLElement).getBoundingClientRect().left - el.getBoundingClientRect().left - el.clientLeft + el.scrollLeft;
  return Math.min(x, el.scrollWidth - el.clientWidth);
};

type View = (c: GbCard) => NsfwMode;

function Slides({ game, slides, lib, view }: { game: GameId; slides: BannerSlide[]; lib: LibIndex; view: View }) {
  const track = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState(0);
  const n = slides.length;
  const cur = Math.min(at, n - 1);

  /** Glide to slide `i`. */
  const show = useCallback((i: number) => {
    const el = track.current;
    if (el && el.children[i]) glideTo(el, "x", leftOf(el, i));
  }, []);
  /** The slide the track rests on, or is gliding to, so quick steps each go one further. */
  const target = useCallback((): number => {
    const el = track.current;
    if (!el) return 0;
    const x = glideTarget(el, "x");
    let best = 0;
    for (let i = 1; i < el.children.length; i++) if (Math.abs(leftOf(el, i) - x) < Math.abs(leftOf(el, best) - x)) best = i;
    return best;
  }, []);
  /** One slide on, going round: past the last comes the first, before the first the last. */
  const step = useCallback((dir: -1 | 1) => {
    const len = track.current?.children.length ?? 0;
    if (len > 1) show((target() + dir + len) % len);
  }, [show, target]);

  useEffect(() => {
    const el = track.current;
    if (!el) return;
    const lefts = () => [...el.children].map((_, i) => leftOf(el, i));
    let prev: number | null = null, heading = 0, still = 0;
    let drag: { id: number; x: number; left: number; moved: boolean } | null = null;
    let dragged = false;
    // a drag or a swipe that stops between two slides goes on to the next one the way it was going, so each turns
    // whole slides
    const settle = () => {
      if (drag) return;
      const x = el.scrollLeft, max = el.scrollWidth - el.clientWidth;
      const ls = lefts();
      if (x <= 1 || x >= max - 1 || ls.some((l) => Math.abs(l - x) < 2)) return;
      const to = heading >= 0 ? ls.find((l) => l > x) : [...ls].reverse().find((l) => l < x);
      if (to !== undefined) glideTo(el, "x", Math.min(to, max));
    };
    const onScroll = () => {
      if (prev !== null && el.scrollLeft !== prev) heading = Math.sign(el.scrollLeft - prev);
      prev = el.scrollLeft;
      const ls = lefts();
      let best = 0;
      ls.forEach((l, i) => { if (Math.abs(l - el.scrollLeft) < Math.abs(ls[best]! - el.scrollLeft)) best = i; });
      setAt(best);
      clearTimeout(still);
      still = window.setTimeout(settle, 160);
    };
    // a mouse drag or a touch swipe pans the slides (the track doesn't scroll by itself, so the wheel never turns
    // them; up-and-down touch still scrolls the page)
    const down = (e: PointerEvent) => {
      if (e.button === 0 && !drag) drag = { id: e.pointerId, x: e.clientX, left: el.scrollLeft, moved: false };
    };
    const move = (e: PointerEvent) => {
      if (!drag || drag.id !== e.pointerId) return;
      const dx = e.clientX - drag.x;
      if (!drag.moved) {
        if (Math.abs(dx) < 6) return;
        drag.moved = true;
        el.setPointerCapture(e.pointerId);
        el.classList.add("is-dragging");
      }
      el.scrollLeft = drag.left - dx;
    };
    const up = (e: PointerEvent) => {
      if (!drag || drag.id !== e.pointerId) return;
      const moved = drag.moved;
      drag = null;
      if (!moved) return;
      el.classList.remove("is-dragging");
      dragged = true;
      window.setTimeout(() => { dragged = false; }, 0);
      settle();
    };
    // a drag that started on a slide or a button doesn't open or press it
    const click = (e: Event) => { if (dragged) { e.stopPropagation(); e.preventDefault(); dragged = false; } };
    el.addEventListener("scroll", onScroll, { passive: true });
    el.addEventListener("pointerdown", down);
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
    el.addEventListener("click", click, true);
    return () => {
      clearTimeout(still);
      el.removeEventListener("scroll", onScroll);
      el.removeEventListener("pointerdown", down);
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
      el.removeEventListener("click", click, true);
    };
  }, []);

  // on to the next slide when the thumbnail's bar is full. The bar is the clock, so the two can't drift apart
  const box = useRef<HTMLElement>(null);
  const holds = useTurnHolds(box, n > 1);

  const items = () => [...(track.current?.querySelectorAll<HTMLElement>(".gb-banner-slide") ?? [])];
  // Left and Right from a slide or anything in it go to the slide next to it, round past either end; Home and End
  // go to the first and last
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || behindLayer(e.currentTarget)) return;
    const list = items();
    const i = list.findIndex((s) => s.contains(document.activeElement));
    const to = e.key === "ArrowLeft" ? i - 1 : e.key === "ArrowRight" ? i + 1 : e.key === "Home" ? 0 : e.key === "End" ? list.length - 1 : null;
    if (i < 0 || to === null) return;
    e.preventDefault();
    const j = (to + list.length) % list.length;
    list[j]!.focus({ preventScroll: true });
    show(j);
  };
  // focus that lands in a slide (Tab, a controller's D-pad) brings the whole slide in
  const onFocus = (e: FocusEvent<HTMLDivElement>) => {
    const s = (e.target as HTMLElement).closest(".gb-banner-slide");
    const i = s ? items().indexOf(s as HTMLElement) : -1;
    if (i >= 0) show(i);
  };

  return (
    <section ref={box} className="gb-banner" data-held={holds || undefined} aria-label={t("Trending mods and the mod of the day")}>
      <div className={`gb-banner-stage${n > 1 ? " has-arrows" : ""}`}>
        <div ref={track} className="gb-banner-track" onKeyDown={onKey} onFocus={onFocus} onDragStart={(e) => e.preventDefault()}>
          {slides.map((s, i) => (
            <Slide key={s.card.id} game={game} slide={s} lib={lib} view={view(s.card)} current={i === cur}
              label={t("{i} of {n}. {tag}: {name}", { i: String(i + 1), n: String(n), tag: s.tag, name: s.card.name })} />
          ))}
        </div>
        {n > 1 && <>
          <button type="button" className="gb-banner-arrow is-prev" tabIndex={-1} aria-label={t("Previous (Left arrow)")} title={t("Previous (Left arrow)")}
            onMouseDown={keepFocus} onClick={() => step(-1)}><Icon name="back" /></button>
          <button type="button" className="gb-banner-arrow is-next" tabIndex={-1} aria-label={t("Next (Right arrow)")} title={t("Next (Right arrow)")}
            onMouseDown={keepFocus} onClick={() => step(1)}><Icon name="chevron" /></button>
        </>}
      </div>
      <div className="gb-banner-nav">
        {n > 1 && (
          <div className="gb-banner-thumbs" role="group" aria-label={t("Slides")} style={{ "--n": n } as CSSProperties}>
            {slides.map((s, i) => <Thumb key={s.card.id} slide={s} blurred={view(s.card) !== "show"} current={i === cur} onPick={() => show(i)} onFull={holds === null ? undefined : () => step(1)} />)}
          </div>
        )}
        <Button size="sm" variant="ghost" icon="hide" title={hideTip()} onClick={hideBanner}>{t("Not interested")}</Button>
      </div>
    </section>
  );
}

/** Whether the slides wait now: true while they do, null when they never turn by themselves (one slide, less motion). */
function useTurnHolds(box: RefObject<HTMLElement | null>, turns: boolean): boolean | null {
  const [held, setHeld] = useState<boolean | null>(turns ? true : null);
  useEffect(() => {
    const el = box.current;
    if (!el || !turns) { setHeld(null); return; }
    const root = document.documentElement;
    let seen = false;
    const look = () => {
      const m = root.dataset.motion;
      if (m === "reduced" || m === "0" || root.dataset.motionScroll === "off") { setHeld(null); return; }
      const keys = root.classList.contains("kbd") || root.classList.contains("pad");
      setHeld(!seen || document.hidden || !document.hasFocus() || behindLayer(el) || !!el.querySelector(".is-dragging") || el.matches(":hover") || (keys && el.contains(document.activeElement)));
    };
    // most of it has to be in view
    const eye = new IntersectionObserver((e) => { seen = e[e.length - 1]!.intersectionRatio >= .6; look(); }, { threshold: [0, .6] });
    eye.observe(el);
    // windows over the page and a change of motion have no event of their own
    const every = window.setInterval(look, 500);
    const own = ["pointerenter", "pointerleave", "focusin", "focusout", "pointerup"] as const;
    for (const e of own) el.addEventListener(e, look);
    window.addEventListener("focus", look); window.addEventListener("blur", look); document.addEventListener("visibilitychange", look);
    return () => {
      eye.disconnect();
      window.clearInterval(every);
      for (const e of own) el.removeEventListener(e, look);
      window.removeEventListener("focus", look); window.removeEventListener("blur", look); document.removeEventListener("visibilitychange", look);
    };
  }, [box, turns]);
  return held;
}

/** A small picture of one slide under the banner: a click goes to it. `onFull`: its bar ran full, so the next one is due (none: the
 *  slides don't turn by themselves, and there's no bar). */
function Thumb({ slide, blurred, current, onPick, onFull }: { slide: BannerSlide; blurred: boolean; current: boolean; onPick: () => void; onFull?: () => void }) {
  const { card } = slide;
  const [broken, setBroken] = useState(false);
  const src = imageAt(card.image, 220);
  const tip = `${slide.tag}: ${card.name}`;
  return (
    <button type="button" className={`gb-banner-thumb${current ? " on" : ""}${blurred ? " is-nsfw" : ""}`} tabIndex={-1}
      aria-current={current || undefined} aria-label={tip} title={tip} onMouseDown={keepFocus} onClick={onPick}>
      {src && !broken
        ? <LazyImg src={src} alt="" decoding="async" draggable={false} onError={() => setBroken(true)} />
        : <Icon name="image" />}
      {current && onFull && <i className="gb-banner-turn" aria-hidden="true" onAnimationEnd={onFull} />}
    </button>
  );
}

function Slide({ game, slide, lib, view, current, label }: { game: GameId; slide: BannerSlide; lib: LibIndex; view: NsfwMode; current: boolean; label: string }) {
  const { card } = slide;
  const q = useQueueItem(game, card.id);
  const quick = quickAction(game, card.id, lib, q);
  const steady = useSteady(quick.text);
  const [busy, setBusy] = useState(false);
  const [broken, setBroken] = useState(false);
  const blurred = view !== "show";
  const src = imageAt(card.image, 800);
  // only the slide in view is a Tab stop, with its buttons
  const tab = current ? 0 : -1;
  const open = () => openGbMod(card.id);
  const run = async () => {
    if (busy) { stillBusy(); return; }
    if (!steady.counts()) return;
    setBusy(true);
    try { await quick.run(); } finally { setBusy(false); }
  };
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.target !== e.currentTarget || behindLayer(e.currentTarget)) return;
    if (e.key === "Enter" || e.key === " ") { e.preventDefault(); open(); }
    else if ((e.key === "i" || e.key === "I") && !e.ctrlKey && !e.altKey && !e.metaKey) { e.preventDefault(); void run(); }
  };
  // the mod's menu with one for the banner before its last ones, Not interested and Hide mods from, for keyboard and controller
  const menu = (): MenuEntry[] => {
    const items = menuFor("gbmod", { game, card });
    const last = items.lastIndexOf("-") + 1;
    return [...items.slice(0, last), { label: t("Hide banner"), icon: "hide", title: hideTip(), onClick: hideBanner }, "-", ...items.slice(last)];
  };
  return (
    <div className={`gb-banner-slide${blurred ? " is-nsfw" : ""}`} role="group" tabIndex={tab} data-pad-x aria-label={label}
      title={card.name} onClick={open} onKeyDown={onKey} onContextMenu={menuHandler(menu)}>
      <span className="gb-banner-img">
        {src && !broken
          ? <LazyImg src={src} alt="" decoding="async" draggable={false} onError={() => setBroken(true)} />
          : <span className="gb-img-broken"><Icon name="image" /></span>}
        {blurred && <span className="gb-nsfw-badge" title={t("Marked for adults on GameBanana")}>18+</span>}
        {view === "show" && card.nsfw && card.rated !== "show" && <span className="gb-nsfw-mark" title={t("Marked for adults on GameBanana")}>18+</span>}
      </span>
      <span className="gb-banner-info">
        <span className="gb-banner-tag" title={slide.why}><Icon name={slide.icon} />{slide.tag}</span>
        <span className="gb-banner-t">{card.name}</span>
        {card.character
          ? <CharLink browse game={game} name={card.character} className="gb-banner-c" tabIndex={-1} />
          : card.category && <CategoryLink game={game} category={card.category} className="gb-banner-c is-cat" tabIndex={-1} />}
        <span className="gb-banner-meta">
          {card.submitter && <CreatorLink id={card.submitter.id} name={card.submitter.name} avatar={card.submitter.avatar} modId={card.id} className="gb-banner-by"
            tabIndex={-1} style={card.submitter.style} hoverAvatar={card.submitter.hoverAvatar} />}
          <span className="gb-stat" title={tn(card.likes, "{n} like", "{n} likes")}><Icon name="heart" />{formatCount(card.likes)}</span>
          {card.views > 0 && <span className="gb-stat" title={tn(card.views, "{n} view", "{n} views")}><Icon name="eye" />{formatCount(card.views)}</span>}
        </span>
        {/* a press while the button works is no press on the slide */}
        <span className="gb-banner-a" onClick={(e) => { if ((e.target as HTMLElement).closest("button")) e.stopPropagation(); }}>
          <Button variant="primary" icon={quick.icon} busy={busy} title={quick.label} tabIndex={tab} data-pad-x-target pad="x" {...steady.over}
            onClick={(e) => { e.stopPropagation(); void run(); }}>{quick.text}</Button>
          <Button variant="secondary" icon="info" title={t("Open the mod's page (Enter)")} tabIndex={tab}
            onClick={(e) => { e.stopPropagation(); open(); }}>{t("View details")}</Button>
        </span>
      </span>
    </div>
  );
}
