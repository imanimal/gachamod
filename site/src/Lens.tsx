import { useEffect, useMemo, useRef, useState } from "react";

// Liquid glass without a library: an SVG displacement filter used as a backdrop-filter (Chromium). The map is drawn
// once on a canvas: each pixel's red and green say how far to bend the backdrop, strongest at the rim like a drop of
// water. Each colour channel bends a little differently, which gives the rim its rainbow edge.
const SIZE = 200;

function lensMap(size: number): string {
  const c = document.createElement("canvas");
  c.width = c.height = size;
  const ctx = c.getContext("2d")!;
  const img = ctx.createImageData(size, size);
  const r = size / 2;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const dx = (x + 0.5 - r) / r, dy = (y + 0.5 - r) / r;
      const d = Math.hypot(dx, dy);
      const i = (y * size + x) * 4;
      // Pull samples toward the centre (magnify), hardest near the edge.
      const k = d < 1 ? Math.pow(d, 2.6) : 0;
      img.data[i] = 128 - dx * k * 127;
      img.data[i + 1] = 128 - dy * k * 127;
      img.data[i + 2] = 128;
      img.data[i + 3] = 255;
    }
  }
  ctx.putImageData(img, 0, 0);
  return c.toDataURL();
}

export function LensFilter() {
  const href = useMemo(() => lensMap(SIZE), []);
  const chan = (scale: number, matrix: string, out: string) => (
    <>
      <feDisplacementMap in="SourceGraphic" in2="map" scale={scale} xChannelSelector="R" yChannelSelector="G" result={out + "d"} />
      <feColorMatrix in={out + "d"} type="matrix" values={matrix} result={out} />
    </>
  );
  return (
    <svg width="0" height="0" style={{ position: "absolute" }} aria-hidden="true">
      <filter id="liquid-lens" x="0" y="0" width={SIZE} height={SIZE} filterUnits="userSpaceOnUse"
        primitiveUnits="userSpaceOnUse" colorInterpolationFilters="sRGB">
        <feImage href={href} x="0" y="0" width={SIZE} height={SIZE} result="map" preserveAspectRatio="none" />
        {chan(92, "1 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0", "r")}
        {chan(84, "0 0 0 0 0  0 1 0 0 0  0 0 0 0 0  0 0 0 1 0", "g")}
        {chan(76, "0 0 0 0 0  0 0 0 0 0  0 0 1 0 0  0 0 0 1 0", "b")}
        <feBlend in="r" in2="g" mode="screen" result="rg" />
        <feBlend in="rg" in2="b" mode="screen" />
      </filter>
    </svg>
  );
}

export interface ExampleMod {
  character: string;
  skin: string;
  game: string;
  folder: string;
  section: string;
  hash: string;
  colour: string;
}

export const EXAMPLE_MODS: ExampleMod[] = [
  { character: "Ellen", skin: "Bunny", game: "Zenless Zone Zero", folder: "Ellen - Bunny", section: "TextureOverrideEllenBody", hash: "3e5d1f0a", colour: "#ff9a1f" },
  { character: "Furina", skin: "Maid dress", game: "Genshin Impact", folder: "Furina - Maid dress", section: "TextureOverrideFurinaDress", hash: "c71b9e42", colour: "#e9c46a" },
  { character: "Firefly", skin: "Black coat", game: "Honkai: Star Rail", folder: "Firefly - Black coat", section: "TextureOverrideFireflyCoat", hash: "08a4d6b3", colour: "#b9a6ff" },
  { character: "Camellya", skin: "Summer", game: "Wuthering Waves", folder: "Camellya - Summer", section: "TextureOverrideCamellyaBody", hash: "9f62c0e7", colour: "#5fd1c2" },
];

// The mod list as gachamod shows it, with the Mods folder as 3DMigoto reads it underneath. The lens shows the folder.
export default function LensPanel() {
  const [on, setOn] = useState<boolean[]>([true, false, true, false]);
  const panel = useRef<HTMLDivElement>(null);
  const lens = useRef<HTMLDivElement>(null);
  const pos = useRef({ x: 0, y: 0, tx: 0, ty: 0 });

  // Start the lens over the first row so the page is complete before anyone touches it.
  useEffect(() => {
    const el = panel.current;
    if (!el) return;
    const b = el.getBoundingClientRect();
    const p = pos.current;
    p.x = p.tx = Math.min(b.width * 0.62, b.width - SIZE / 2);
    p.y = p.ty = 92;
    let raf = 0;
    const tick = () => {
      p.x += (p.tx - p.x) * 0.18;
      p.y += (p.ty - p.y) * 0.18;
      el.style.setProperty("--lx", `${p.x}px`);
      el.style.setProperty("--ly", `${p.y}px`);
      raf = Math.abs(p.tx - p.x) + Math.abs(p.ty - p.y) > 0.3 ? requestAnimationFrame(tick) : 0;
    };
    const go = () => { if (!raf) raf = requestAnimationFrame(tick); };
    tick();
    const move = (e: PointerEvent) => {
      const r = el.getBoundingClientRect();
      p.tx = Math.max(0, Math.min(r.width, e.clientX - r.left));
      p.ty = Math.max(0, Math.min(r.height, e.clientY - r.top));
      go();
    };
    const key = (e: KeyboardEvent) => {
      const step = e.shiftKey ? 60 : 20;
      const r = el.getBoundingClientRect();
      if (e.key === "ArrowLeft") p.tx -= step;
      else if (e.key === "ArrowRight") p.tx += step;
      else if (e.key === "ArrowUp") p.ty -= step;
      else if (e.key === "ArrowDown") p.ty += step;
      else return;
      e.preventDefault();
      p.tx = Math.max(0, Math.min(r.width, p.tx));
      p.ty = Math.max(0, Math.min(r.height, p.ty));
      go();
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerdown", move);
    const l = lens.current!;
    l.addEventListener("keydown", key);
    return () => { cancelAnimationFrame(raf); el.removeEventListener("pointermove", move); el.removeEventListener("pointerdown", move); l.removeEventListener("keydown", key); };
  }, []);

  const flip = (i: number) => setOn((s) => s.map((v, j) => (j === i ? !v : v)));

  return (
    <div className="lens-panel" ref={panel}>
      <div className="lens-bar">
        <span>Mods</span>
        <span className="lens-bar-note">Example mods</span>
      </div>
      <ul className="mods app-layer">
        {EXAMPLE_MODS.map((m, i) => (
          <li key={m.folder} className={on[i] ? "" : "is-off"}>
            <span className="thumb" style={{ background: m.colour }} aria-hidden="true">{m.character[0]}</span>
            <span className="mod-text">
              <b>{m.character}</b> <span>{m.skin}</span>
              <small>{m.game}</small>
            </span>
            <button type="button" role="switch" aria-checked={on[i]} className="switch" onClick={() => flip(i)}
              title={on[i] ? `Turn off ${m.character} - ${m.skin}` : `Turn on ${m.character} - ${m.skin}`}>
              <span />
            </button>
          </li>
        ))}
      </ul>
      <ul className="mods disk-layer" aria-hidden="true">
        {EXAMPLE_MODS.map((m, i) => (
          <li key={m.folder} className={on[i] ? "" : "is-off"}>
            <span className="folder">
              Mods\<em className={on[i] ? "prefix" : "prefix is-shown"}>DISABLED </em>{m.folder}\
            </span>
            <code>[{m.section}] hash = {m.hash}</code>
          </li>
        ))}
      </ul>
      <div className="lens" ref={lens} tabIndex={0} role="img"
        aria-label="Lens over the mod list. It shows each mod's folder in the Mods folder. Move it with the arrow keys."
        title="Move with the mouse, a finger, or the arrow keys" />
    </div>
  );
}
