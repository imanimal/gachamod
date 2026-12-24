import { useEffect, useRef, type ReactNode } from "react";
import { metal } from "./metal";

// The download button, in the logo's liquid metal (drawn by metal.ts): an outline in the theme's colour that fills
// with silver metal from under the pointer, swells under it, and ripples from a press. With effects off, or without
// WebGL, it's a plain outline that turns silver. With `inHero`, the hero's own liquid metal (Mark.tsx) draws it
// instead, as part of the same surface as the drop that follows the pointer.
export default function MetalButton({ href, children, small, live, inHero, onClick }: { href: string; children: ReactNode; small?: boolean; live: boolean; inHero?: boolean; onClick?: () => void }) {
  const host = useRef<HTMLAnchorElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => (live ? metal(canvas.current!, host.current!) ?? undefined : undefined), [live]);
  return (
    <a ref={host} className={`mbtn${small ? " sm" : ""}`} href={href} onClick={onClick} data-metal={inHero ? "button" : undefined}>
      <canvas ref={canvas} className="mbtn-metal" aria-hidden="true" />
      <span className="mbtn-label">{children}</span>
    </a>
  );
}
