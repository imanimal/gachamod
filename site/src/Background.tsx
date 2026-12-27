import { memo, useEffect, useRef } from "react";
import { toLch, toRgb, towards } from "./colour";
import { compiled, watchLoss } from "./compiled";
import { fronts } from "./dot";
import { currentLook } from "./look";
import { fineness, onFineness, pace } from "./pace";
import { expect, ready } from "./ready";
import { makeWaves, type Waves } from "./waves";

/** The slow moving colour behind the page (waves.ts), which blends over to the look the page wears. A look that comes with a drop comes
 *  over it from where that landed, along with the metal's wave (dot.ts). It draws while the hero
 *  or the theme screen is in view. On the other screens it's dimmed and nearly covered, and stands still. */
export default memo(function Background({ onFail }: { onFail: () => void }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const el = canvas.current!, gl = el.getContext("webgl2", { antialias: false, depth: false, powerPreference: "high-performance" });
    if (!gl) { onFail(); return; }
    expect("background");
    let waves: Waves | null = null, over = false, frame = 0, last = 0, time = 0;
    const seen = new Set<Element>(), wanted = () => currentLook().shader.map(toLch);
    let looks = [{ id: 0, colours: wanted() }]; // the ones to be seen, each coming over the one before
    const draw = (now: number) => {
      frame = 0;
      if (!waves) return;
      pace(now - last);
      const dt = Math.min(0.05, Math.max(0, now - last) / 1000), k = 1 - Math.exp(-dt / 0.3);
      last = now;
      time += dt;
      const on = fronts(), newest = on.at(-1);
      if (newest && newest.id > looks.at(-1)!.id) looks = [...looks.slice(-2), { id: newest.id, colours: wanted() }];
      const top = looks.at(-1)!, to = wanted();
      top.colours = top.colours.map((c, i) => towards(c, to[i], k));
      // one whose wave is gone has come all the way
      const done = looks.reduce((n, l, i) => (on.some((f) => f.id === l.id) ? n : i), 0);
      if (done > 0) looks = looks.slice(done);
      const three = [looks[0], looks[1] ?? looks[0], looks[2] ?? looks[1] ?? looks[0]], wide = 0.3 * Math.min(innerWidth, innerHeight);
      const edges = [1, 2].flatMap((i) => { const f = on.find((q) => q.id === looks[i]?.id); return f ? [f.x, f.run + wide * f.run / f.far, wide, 1] : looks[i] ? [0, 0, 1, 0] : [0, -10, 1, 1]; }); // (one that isn't there hasn't come at all)
      waves.draw(time, three.flatMap((l) => l.colours.flatMap(toRgb)), edges, [el.clientWidth, el.clientHeight]);
      if (seen.size) frame = requestAnimationFrame(draw);
    };
    const wake = () => { if (!frame && waves) { last = performance.now(); frame = requestAnimationFrame(draw); } };
    const start = () => makeWaves(gl).then((w) => {
      if (over) return;
      waves = w;
      w.size(el.width, el.height);
      draw(performance.now());
      void compiled(gl).then(() => ready("background"));
    }, () => { if (!over && !gl.isContextLost()) onFail(); });

    // one of its pixels is one of the page's, whatever the screen's scale: that's the grain's size
    const fit = () => {
      const w = Math.max(1, Math.floor(el.clientWidth * fineness())), h = Math.max(1, Math.floor(el.clientHeight * fineness()));
      if (el.width === w && el.height === h) return;
      el.width = w; el.height = h;
      waves?.size(w, h);
      wake();
    };
    fit();
    void start();
    const sizes = new ResizeObserver(fit);
    sizes.observe(el);
    const finer = onFineness(fit);
    const io = new IntersectionObserver((es) => {
      es.forEach((e) => { if (e.isIntersecting) seen.add(e.target); else seen.delete(e.target); });
      if (seen.size) wake();
    }, { rootMargin: "-1px 0px" }); // (a screen that ends right at the window's edge counts as in view without it)
    document.querySelectorAll(".hero, #themes").forEach((s) => io.observe(s));
    const lost = () => { waves = null; }, back = () => void start(), given = watchLoss(el, onFail);
    el.addEventListener("webglcontextlost", lost);
    el.addEventListener("webglcontextrestored", back);
    return () => {
      over = true;
      cancelAnimationFrame(frame);
      sizes.disconnect();
      finer();
      io.disconnect();
      given();
      el.removeEventListener("webglcontextlost", lost);
      el.removeEventListener("webglcontextrestored", back);
      ready("background");
    };
  }, [onFail]);
  return <canvas ref={canvas} className="waves" />;
});
