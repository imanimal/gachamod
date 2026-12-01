// The banner at the top of Browse's main listing (GbBrowser, not while searching or filtering): the mod of the day,
// then mods trending on GameBanana, one wide slide at a time (bannerPicks.ts has the sources). The arrow keys, the
// arrow buttons, the dots, the wheel, a mouse drag and touch move between slides, and it never moves by itself.
// Enter or a click opens a slide's mod page, I (X on a controller) runs its main button, right-click gives the mod
// menu. Hide turns it off, with Undo; Settings, GameBanana and Browse's Filters turn it back on. Owner: BROWSE area.
import { useCallback, useEffect, useMemo, useRef, useState, type FocusEvent, type KeyboardEvent, type MouseEvent } from "react";
import type { GameId } from "../../lib/api";
import { imageAt, type GbCard } from "../../lib/gamebanana";
import { useCreators, useHiddenMods, useNsfw, type NsfwMode } from "../../lib/prefs";
import { glideTo } from "../../lib/smoothScroll";
import { Button, IconButton, Waiting, behindLayer, formatCount } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { CategoryLink, CharLink, CreatorLink } from "../../ui/Links";
import { LazyImg } from "../../ui/LazyImg";
import { menuFor, menuHandler } from "../../ui/ContextMenu";
import { bannerPref, useBannerSlides, type BannerContext, type BannerSlide } from "./bannerPicks";
import { useQueueItem } from "./cardQueue";
import { quickAction } from "./quickAction";
import { useSideScroll } from "./sideScroll";
import { openGbMod, useLibIndex, type LibIndex } from "./state";
import { t, tn } from "../../lib/i18n";
import "./banner.css";

export function Banner({ game, gbId }: { game: GameId; gbId: number }) {
  const on = bannerPref.use();
  const nsfw = useNsfw();
  const creators = useCreators();
  const hidden = useHiddenMods();
  const lib = useLibIndex(game);
  const blocked = useMemo(() => Object.values(creators).filter((c) => c.blocked).map((c) => c.id).sort((a, b) => a - b), [creators]);
  const key = `${nsfw}|${blocked.join(",")}|${hidden.join(",")}|${lib.byMod.size}`;
  const ctx = useMemo<BannerContext>(() => ({
    game, gbId, nsfw,
    shown: (c: GbCard) => !(c.submitter && blocked.includes(c.submitter.id)) && !hidden.includes(c.id) && !(nsfw === "hide" && c.nsfw),
    installed: (id: number) => lib.byMod.has(id),
  }), [game, gbId, key]); // eslint-disable-line react-hooks/exhaustive-deps
  const slides = useBannerSlides(on, ctx, key);
  if (!on || (slides && !slides.length)) return null;
  if (!slides) {
    return (
      <Waiting className="gb-banner-wait" what={t("Asking GameBanana for trending mods")}>
        <span className="gb-banner-skel skel" aria-hidden="true" />
      </Waiting>
    );
  }
  return <Slides game={game} slides={slides} lib={lib} nsfw={nsfw} />;
}

const keepFocus = (e: MouseEvent) => e.preventDefault();

function Slides({ game, slides, lib, nsfw }: { game: GameId; slides: BannerSlide[]; lib: LibIndex; nsfw: NsfwMode }) {
  const track = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState(0);
  const n = slides.length;
  const cur = Math.min(at, n - 1);
  useSideScroll(track, [n]);

  /** Glide to slide `i`. */
  const show = useCallback((i: number) => {
    const el = track.current;
    const s = el?.children[i] as HTMLElement | undefined;
    if (el && s) glideTo(el, "x", Math.min(s.offsetLeft, el.scrollWidth - el.clientWidth));
  }, []);
  const step = (dir: -1 | 1) => show(Math.max(0, Math.min(n - 1, cur + dir)));

  useEffect(() => {
    const el = track.current;
    if (!el) return;
    const lefts = () => [...el.children].map((c) => (c as HTMLElement).offsetLeft);
    let prev = el.scrollLeft, heading = 0, still = 0;
    let drag: { id: number; x: number; left: number; moved: boolean } | null = null;
    let dragged = false;
    // a scroll that stops between two slides goes on to the next one the way it was going, so the wheel, a flick and
    // a drag each turn whole slides
    const settle = () => {
      if (drag) return;
      const x = el.scrollLeft, max = el.scrollWidth - el.clientWidth;
      const ls = lefts();
      if (x <= 1 || x >= max - 1 || ls.some((l) => Math.abs(l - x) < 2)) return;
      const to = heading >= 0 ? ls.find((l) => l > x) : [...ls].reverse().find((l) => l < x);
      if (to !== undefined) glideTo(el, "x", Math.min(to, max));
    };
    const onScroll = () => {
      if (el.scrollLeft !== prev) heading = Math.sign(el.scrollLeft - prev);
      prev = el.scrollLeft;
      const ls = lefts();
      let best = 0;
      ls.forEach((l, i) => { if (Math.abs(l - el.scrollLeft) < Math.abs(ls[best]! - el.scrollLeft)) best = i; });
      setAt(best);
      clearTimeout(still);
      still = window.setTimeout(settle, 160);
    };
    // a mouse drag pans the slides (touch scrolls them by itself)
    const down = (e: PointerEvent) => {
      if (e.pointerType === "mouse" && e.button === 0) drag = { id: e.pointerId, x: e.clientX, left: el.scrollLeft, moved: false };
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

  const items = () => [...(track.current?.querySelectorAll<HTMLElement>(".gb-banner-slide") ?? [])];
  // Left and Right (Home, End) from a slide or anything in it go to the slide next to it
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || behindLayer(e.currentTarget)) return;
    const list = items();
    const i = list.findIndex((s) => s.contains(document.activeElement));
    const to = e.key === "ArrowLeft" ? i - 1 : e.key === "ArrowRight" ? i + 1 : e.key === "Home" ? 0 : e.key === "End" ? list.length - 1 : null;
    if (i < 0 || to === null) return;
    e.preventDefault();
    const j = Math.max(0, Math.min(list.length - 1, to));
    list[j]!.focus({ preventScroll: true });
    show(j);
  };
  // focus that lands in a slide (Tab, a controller's D-pad) brings the whole slide in
  const onFocus = (e: FocusEvent<HTMLDivElement>) => {
    const s = (e.target as HTMLElement).closest(".gb-banner-slide");
    const i = s ? items().indexOf(s as HTMLElement) : -1;
    if (i >= 0) show(i);
  };
  const hide = () => { void bannerPref.set(false, t("Hid the Browse banner"), true); };

  return (
    <section className="gb-banner" aria-label={t("Mod of the day and trending mods")}>
      <div ref={track} className="gb-banner-track" onKeyDown={onKey} onFocus={onFocus} onDragStart={(e) => e.preventDefault()}>
        {slides.map((s, i) => (
          <Slide key={s.card.id} game={game} slide={s} lib={lib} nsfw={nsfw} current={i === cur}
            label={t("{i} of {n}. {tag}: {name}", { i: String(i + 1), n: String(n), tag: s.tag, name: s.card.name })} />
        ))}
      </div>
      <div className="gb-banner-nav">
        {n > 1 && (
          <div className="gb-banner-dots" role="group" aria-label={t("Slides")}>
            {slides.map((s, i) => (
              <button key={s.card.id} type="button" className={`gb-banner-dot${i === cur ? " on" : ""}`} tabIndex={-1} aria-current={i === cur || undefined}
                aria-label={`${s.tag}: ${s.card.name}`} title={`${s.tag}: ${s.card.name}`} onMouseDown={keepFocus} onClick={() => show(i)} />
            ))}
          </div>
        )}
        <span className="grow" />
        {n > 1 && <>
          <IconButton size="sm" icon="left" label={t("Previous (Left arrow)")} disabled={cur === 0} tabIndex={-1} onMouseDown={keepFocus} onClick={() => step(-1)} />
          <IconButton size="sm" icon="right" label={t("Next (Right arrow)")} disabled={cur >= n - 1} tabIndex={-1} onMouseDown={keepFocus} onClick={() => step(1)} />
        </>}
        <IconButton size="sm" icon="hide" label={t("Hide the banner. Ctrl+Z brings it back")} onClick={hide} />
      </div>
    </section>
  );
}

function Slide({ game, slide, lib, nsfw, current, label }: { game: GameId; slide: BannerSlide; lib: LibIndex; nsfw: NsfwMode; current: boolean; label: string }) {
  const { card } = slide;
  const q = useQueueItem(game, card.id);
  const quick = quickAction(game, card.id, lib, q);
  const [busy, setBusy] = useState(false);
  const [broken, setBroken] = useState(false);
  const blurred = card.nsfw && nsfw === "blur";
  const src = imageAt(card.image, 800);
  // only the slide in view is a Tab stop, with its buttons
  const tab = current ? 0 : -1;
  const open = () => openGbMod(card.id);
  const run = async () => {
    if (busy) return;
    setBusy(true);
    try { await quick.run(); } finally { setBusy(false); }
  };
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.target !== e.currentTarget || behindLayer(e.currentTarget)) return;
    if (e.key === "Enter" || e.key === " ") { e.preventDefault(); open(); }
    else if ((e.key === "i" || e.key === "I") && !e.ctrlKey && !e.altKey && !e.metaKey) { e.preventDefault(); void run(); }
  };
  return (
    <div className={`gb-banner-slide${blurred ? " is-nsfw" : ""}`} role="group" tabIndex={tab} data-pad-x aria-label={label}
      title={card.name} onClick={open} onKeyDown={onKey} onContextMenu={menuHandler(() => menuFor("gbmod", { game, card }))}>
      <span className="gb-banner-img">
        {src && !broken
          ? <LazyImg src={src} alt="" decoding="async" draggable={false} onError={() => setBroken(true)} />
          : <span className="gb-img-broken"><Icon name="image" /></span>}
        {card.nsfw && nsfw === "blur" && <span className="gb-nsfw-badge" title={t("Marked for adults on GameBanana")}>18+</span>}
        {card.nsfw && nsfw === "show" && <span className="gb-nsfw-mark" title={t("Marked for adults on GameBanana")}>18+</span>}
      </span>
      <span className="gb-banner-info">
        <span className="gb-banner-tag" title={slide.why}><Icon name={slide.icon} />{slide.tag}</span>
        <span className="gb-banner-t">{card.name}</span>
        {card.character
          ? <CharLink game={game} name={card.character} className="gb-banner-c" tabIndex={-1} />
          : card.category && <CategoryLink game={game} category={card.category} className="gb-banner-c is-cat" tabIndex={-1} />}
        <span className="gb-banner-meta">
          {card.submitter && <CreatorLink id={card.submitter.id} name={card.submitter.name} avatar={card.submitter.avatar} modId={card.id} className="gb-banner-by"
            tabIndex={-1} style={card.submitter.style} hoverAvatar={card.submitter.hoverAvatar} />}
          <span className="gb-stat" title={tn(card.likes, "{n} like", "{n} likes")}><Icon name="heart" />{formatCount(card.likes)}</span>
          {card.views > 0 && <span className="gb-stat" title={tn(card.views, "{n} view", "{n} views")}><Icon name="eye" />{formatCount(card.views)}</span>}
        </span>
        <span className="gb-banner-a">
          <Button variant="primary" icon={quick.icon} busy={busy} title={quick.label} tabIndex={tab} data-pad-x-target
            onClick={(e) => { e.stopPropagation(); void run(); }}>{quick.text}</Button>
          <Button variant="secondary" icon="info" title={t("Open the mod's page (Enter)")} tabIndex={tab}
            onClick={(e) => { e.stopPropagation(); open(); }}>{t("View details")}</Button>
        </span>
      </span>
    </div>
  );
}
