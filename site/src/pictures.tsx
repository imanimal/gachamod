// The product pictures: found by name in shots/ and clips/ (scripts/pictures.mjs and scripts/clips.mjs make them), so
// a new game's picture shows up once its file is there.
import { useEffect, useRef, useState } from "react";
import { watch } from "./arrive";

const shots = import.meta.glob<string>("./shots/*.webp", { eager: true, import: "default" });
const gameIcons = import.meta.glob<string>("./icons/*.webp", { eager: true, import: "default" });
/** The games' icons, by game. */
export const icons = Object.fromEntries(Object.entries(gameIcons).map(([path, url]) => [path.slice(8, -5), url]));
const clips = import.meta.glob<string>("./clips/*.mp4", { eager: true, import: "default" });
export const shot = (name: string): string | undefined => shots[`./shots/${name}.webp`];
/** A card's picture for a game. The ones in gachamod's own theme were taken on Honkai Impact 3rd, which has no other. */
const pictureOf = (card: string, game: string) => `${card}-${game === "default" ? "hi3" : game}`;
export const shotOf = (card: string, game: string) => shot(pictureOf(card, game));
export const hasPicture = (card: string, game: string) => !!shot(pictureOf(card, game));

export const reducedMotion = () => { try { return matchMedia("(prefers-reduced-motion: reduce)").matches; } catch { return false; } };

/** One piece of the app for a feature card. With a clip it plays while it's on screen, and the still shows until then,
 *  or for good with reduced motion or effects off. */
export function Crop({ card, game, alt, still }: { card: string; game: string; alt: string; still: boolean }) {
  const name = pictureOf(card, game), src = clips[`./clips/${name}.mp4`];
  const box = useRef<HTMLDivElement>(null), video = useRef<HTMLVideoElement>(null);
  const [near, setNear] = useState(false);
  const plays = !!src && !still;
  useEffect(() => {
    if (plays) return watch([box.current!], (e) => { if (e.isIntersecting) setNear(true); }, { rootMargin: "400px", landed: true });
  }, [plays]);
  useEffect(() => {
    const v = video.current;
    if (!v) return;
    // it starts a moment after the page has landed on it, so for somebody racing past it doesn't (scroll.ts)
    let soon = 0;
    const stop = watch([v], (e) => {
      clearTimeout(soon);
      if (e.isIntersecting) soon = window.setTimeout(() => { v.play().catch(() => { /* the still stays */ }); }, 650); else v.pause();
    }, { threshold: 0.35, landed: true });
    return () => { clearTimeout(soon); stop(); };
  }, [near, src, plays]);
  return (
    <div ref={box} className="crop" data-float="2">
      <img src={shot(name)} alt={alt} loading="lazy" decoding="async" />
      {plays && near && <video key={src} ref={video} src={src} muted loop playsInline preload="auto" aria-hidden="true"
        onPlaying={(e) => e.currentTarget.classList.add("on")} />}
    </div>
  );
}
