import { useCallback, useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { onArrival, watch } from "./arrive";
import { runOver, standBy } from "./flow";
import { lookOf, stageVars } from "./games";
import { shotOf } from "./pictures";

// A game picked in the hero lets a drop fall to the bottom of the window (Mark.tsx), and what splashes there goes on down the
// page: the first time a screen is reached after a pick, its picture still shows the old game, and the metal runs down over it
// and leaves the new one (flow.ts). Once a pick, and only where the picture changes.

/** What a card shows (`on`), the game that's about to run down over it (`next`), and whether one did (`ring`). `game`: what it
 *  should show. */
export function usePour(game: string, picked: boolean, box: RefObject<HTMLElement | null>) {
  const [on, setOn] = useState(game);
  const [next, setNext] = useState<string | null>(null);
  const [ring, setRing] = useState(false);
  const arrived = useCallback((g: string) => { setOn(g); setRing(true); }, []);
  useEffect(() => { if (!picked) setRing(false); }, [picked]);
  useEffect(() => {
    if (game === on) {
      if (!next) return;
      // the card shows it too now: the one on top goes once that has really been painted
      let gone = false;
      const img = box.current!.querySelector<HTMLImageElement>(":scope > .crop > img");
      void Promise.resolve(img?.decode()).catch(() => {}).then(() => requestAnimationFrame(() => requestAnimationFrame(() => { if (!gone) setNext(null); })));
      return () => { gone = true; };
    }
    if (!picked) { setOn(game); setNext(null); return; } // nothing picked any more: back to its own, without a show
    return watch([box.current!], (e) => { if (e.isIntersecting) setNext(game); }, { rootMargin: "100% 0px" });
  }, [game, on, next, picked, box]);
  return { on, next, ring, arrived };
}

/** What the metal leaves on a card: a ring of itself, and the game's name on it. */
export const Ring = ({ game }: { game: string }) => <><i className="ring" aria-hidden="true" /><b className="ring-name" aria-hidden="true">{lookOf(game).name}</b></>;

/** The new game over a card: its stage and its picture, exactly where the old one is. It comes out behind the metal while the
 *  card's screen arrives, and goes away when the card itself shows the same. Without the metal it's a crossfade. */
export function Pour({ card, game, box, fades, onArrived }: { card: string; game: string; box: RefObject<HTMLElement | null>; fades: boolean; onArrived: (game: string) => void }) {
  const cover = useRef<HTMLDivElement>(null), inside = useRef<HTMLDivElement>(null), img = useRef<HTMLImageElement>(null);
  useLayoutEffect(() => {
    // the picture's own place
    const crop = box.current!.querySelector<HTMLElement>(":scope > .crop")!, to = inside.current!.querySelector<HTMLElement>(".crop")!;
    const put = () => Object.assign(to.style, { left: `${crop.offsetLeft}px`, top: `${crop.offsetTop}px`, width: `${crop.offsetWidth}px`, height: `${crop.offsetHeight}px` });
    put();
    const sizes = new ResizeObserver(put);
    sizes.observe(crop);
    return () => sizes.disconnect();
  }, [box]);
  useEffect(() => {
    const el = box.current!, screen = el.closest<HTMLElement>(".screen")!, crop = el.querySelector<HTMLElement>(":scope > .crop")!, to = inside.current!.querySelector<HTMLElement>(".crop")!;
    // the card is in its place when it arrives, instead of swinging in under the metal
    screen.classList.add("poured-on");
    let gone = false, ready = false;
    const loaded = img.current!.decode().catch(() => {}).then(() => { ready = true; });
    if (!fades) standBy(screen);
    const mark = el.querySelector<SVGElement>(".fcard-mark"), lid = lookOf(game).lid;
    const show = (y: number) => {
      const h = el.clientHeight, at = Math.min(h, y);
      cover.current!.style.transform = `translateY(${at - h}px)`;
      inside.current!.style.transform = `translateY(${h - at}px)`;
      to.style.translate = crop.style.translate; // (it floats with the page, scroll.ts)
      if (mark && y > 0 && cover.current!.getBoundingClientRect().bottom > mark.getBoundingClientRect().bottom) mark.style.setProperty("--lid", lid); // the ball beside the text turns as the metal passes it
    };
    const run = async () => {
      if (gone) return;
      const all = await ((fades ? null : runOver(el, lid, show)) ?? cover.current!.animate({ opacity: [0, 1] }, { duration: 400, fill: "both" }).finished);
      if (gone) return;
      if (all) onArrived(game); else { mark?.style.removeProperty("--lid"); wait(); }
    };
    let stop = () => {};
    const wait = () => { stop = onArrival(el, () => { if (ready) void run(); else void loaded.then(run); }); };
    wait();
    return () => { gone = true; stop(); mark?.style.removeProperty("--lid"); };
  }, [box, game, fades, onArrived]);
  return (
    <div className={fades ? "pour fades" : "pour"} aria-hidden="true" style={stageVars(lookOf(game))}>
      <div ref={cover} className="pour-cover"><div ref={inside} className="pour-in stage"><div className="crop"><img ref={img} src={shotOf(card, game)} alt="" decoding="async" /></div><Ring game={game} /></div></div>
    </div>
  );
}
