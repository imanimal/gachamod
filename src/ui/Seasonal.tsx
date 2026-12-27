// Seasonal touches (Settings, Fun extras; by the date by default): a scene for the time of year over the whole window, drawn the
// theme's way, that never takes a click. ui/season draws it on a thread of its own; this decides which one shows and
// tells it about the window: its size, the title bar's edge, the theme, the pointer, and whether anybody is looking.
// While nobody is (html[data-idle]), or with Theme background motion off, only what hangs on the title bar and lies on the
// floor stays. "By the date" checks the calendar again whenever the window comes back, so a window left open overnight
// changes on its own. html[data-season] dresses the logo (styles/fun.css). Owner: SETTINGS/AI area.
import { useEffect, useRef, useState } from "react";
import { seasonNow, seasonPref, useSeasonPreview, type Season } from "../lib/fun";
import type { StageMessage } from "./season/kit";

export function Seasonal() {
  const pick = seasonPref.use();
  const preview = useSeasonPreview();
  const [, setDay] = useState(() => new Date().toDateString());
  // nothing before the saved pick is read, or a start with Off would flash the season
  const [read, setRead] = useState(false);
  useEffect(() => { void seasonPref.ready.then(() => setRead(true)); }, []);

  useEffect(() => {
    if (pick !== "date") return;
    const check = () => { if (document.visibilityState === "visible") setDay(new Date().toDateString()); };
    window.addEventListener("focus", check);
    document.addEventListener("visibilitychange", check);
    return () => { window.removeEventListener("focus", check); document.removeEventListener("visibilitychange", check); };
  }, [pick]);

  const kind = preview === "off" ? null : preview ?? (read ? seasonNow(pick) : null);
  // the stage outlives its season by the moment it takes to fade
  const [staged, setStaged] = useState(false);
  useEffect(() => { if (kind) setStaged(true); }, [kind]);
  useEffect(() => {
    const r = document.documentElement;
    if (kind) r.dataset.season = kind; else delete r.dataset.season;
    return () => { delete r.dataset.season; };
  }, [kind]);
  return staged ? <Stage season={kind} gone={() => setStaged(false)} /> : null;
}

function Stage({ season, gone }: { season: Season | null; gone: () => void }) {
  const host = useRef<HTMLDivElement>(null);
  const now = useRef({ season, gone });
  now.current = { season, gone };
  const retell = useRef<() => void>(() => {});

  useEffect(() => {
    const el = host.current!, root = document.documentElement;
    const canvas = document.createElement("canvas");
    el.append(canvas);
    let tell: (m: StageMessage) => void = () => {}, close = () => {}, over = false;
    const waiting: StageMessage[] = [];
    const left = () => { if (!over && !now.current.season) now.current.gone(); };
    if (typeof canvas.transferControlToOffscreen === "function") {
      const w = new Worker(new URL("./season/worker.ts", import.meta.url), { type: "module" });
      w.onmessage = left;
      const c = canvas.transferControlToOffscreen();
      w.postMessage({ is: "canvas", canvas: c } satisfies StageMessage, [c]);
      tell = (m) => w.postMessage(m);
      close = () => w.terminate();
    } else {
      tell = (m) => { waiting.push(m); };
      void import("./season/stage").then(({ createStage }) => { if (over) return; tell = createStage(canvas, left); waiting.forEach((m) => tell(m)); });
    }

    const probe = document.createElement("i");
    const accent = () => { probe.style.color = "var(--sig, var(--accent))"; el.append(probe); const c = getComputedStyle(probe).color; probe.remove(); return c; };
    let sized = "", themed = "", aired = "";
    const size = () => {
      // by the layout, not by what is on the screen: during the opening the app is a small tilted picture somewhere in the scene
      const at = (s: string) => { const part = document.querySelector<HTMLElement>(s); if (!part) return null; let x = 0, y = 0; for (let n: HTMLElement | null = part; n; n = n.offsetParent as HTMLElement | null) { x += n.offsetLeft; y += n.offsetTop; } return { x, y, w: part.offsetWidth, h: part.offsetHeight }; };
      const w = el.clientWidth, h = el.clientHeight, bar = at(".app > .titlebar");
      if (!w || !h) return;
      const m: StageMessage = { is: "size", w, h, dpr: devicePixelRatio, ledge: bar ? bar.y + bar.h : 42, pane: at(".app > .view") ?? { x: 0, y: 0, w, h } };
      if (sized !== (sized = JSON.stringify(m))) tell(m);
    };
    const scene = () => {
      const d = root.dataset, theme = d.theme ?? "default", light = d.scheme === "light";
      // Talos-II keeps its sidebar and title bar charcoal unless the whole window is light
      const m: StageMessage = { is: "scene", season: now.current.season, theme, light: light && (theme !== "ef" || "full" in d), paneLight: light, accent: accent() };
      if (themed !== (themed = JSON.stringify(m))) tell(m);
    };
    const air = () => {
      const m: StageMessage = { is: "air", on: !("idle" in root.dataset) && root.dataset.motionBg !== "off" };
      if (aired !== (aired = JSON.stringify(m))) tell(m);
    };
    const all = () => { size(); scene(); air(); };
    all();
    retell.current = all;

    const looks = new MutationObserver(all);
    looks.observe(root, { attributes: true, attributeFilter: ["data-theme", "data-scheme", "data-full", "data-accent", "data-custom", "style", "data-idle", "data-motion-bg", "data-sidebar", "data-density"] });
    const sizes = new ResizeObserver(size);
    sizes.observe(el);
    for (const s of [".app > .titlebar", ".app > .side"]) { const part = document.querySelector(s); if (part) sizes.observe(part); }
    let sent = 0;
    const move = (e: PointerEvent) => {
      if (e.timeStamp - sent < 24) return;
      sent = e.timeStamp;
      tell({ is: "pointer", x: e.clientX, y: e.clientY });
    };
    const away = () => tell({ is: "pointer", x: -999, y: -999 });
    window.addEventListener("pointermove", move, { passive: true });
    root.addEventListener("pointerleave", away);
    return () => {
      over = true; looks.disconnect(); sizes.disconnect(); close(); canvas.remove();
      window.removeEventListener("pointermove", move); root.removeEventListener("pointerleave", away);
    };
  }, []);
  useEffect(() => { retell.current(); }, [season]);
  return <div className="season" ref={host} aria-hidden="true" />;
}
