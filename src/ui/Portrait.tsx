// A character's picture at any size: the sharp one from lib/portraits.ts when there is one, GameBanana's icon
// otherwise, initials when neither loads. Owner: skeleton.
import { useState, type CSSProperties } from "react";
import type { GameId } from "../lib/api";
import { toneOf, usePortrait } from "../lib/portraits";
import { LazyImg } from "./LazyImg";

/** `wait` says what is loading while a new picture comes in, in a pill at the bottom (LazyImg); for big portraits. */
export function Portrait({ game, name, icon, size = 40, className, square, ring, title, wait }:
  { game: GameId | null | undefined; name: string; icon?: string | null; size?: number | string; className?: string; square?: boolean; ring?: boolean; title?: string; wait?: string }) {
  const best = usePortrait(game, name, icon, (typeof size === "number" ? size : /rem$/.test(size) ? parseFloat(size) * 16 : 0) >= 72);
  const [broken, setBroken] = useState<ReadonlySet<string>>(new Set());
  let p = best;
  while (p.src && broken.has(p.src) && p.next) p = p.next;
  const initials = name.split(/[\s:()]+/).filter(Boolean).slice(0, 2).map((w) => w[0]!.toUpperCase()).join("") || "?";
  const dim = typeof size === "number" ? `${size}px` : size;
  const src = p.src && !broken.has(p.src) ? p.src : icon && !broken.has(icon) ? icon : null;
  return (
    <span className={`portrait avatar${square ? " square" : ""}${ring ? " ring" : ""}${p.sharp && src === p.src ? " sharp" : " soft"}${className ? ` ${className}` : ""}`}
      data-tone={toneOf(name)} style={{ width: dim, height: dim } as CSSProperties} title={title}>
      {src
        ? <LazyImg src={src} alt="" decoding="async" draggable={false} wait={wait} onError={() => setBroken((b) => new Set(b).add(src))}
            style={src === p.src ? p.style : undefined} />
        : <span className="avatar-t" style={{ fontSize: `calc(${dim} * .38)` }}>{initials}</span>}
    </span>
  );
}
