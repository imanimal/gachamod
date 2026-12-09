import { Fragment, lazy, Suspense, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { DEFAULT_LOOK, LOOKS, type Look } from "./games";
import LensPanel, { LensFilter } from "./Lens";
import { metal, setMetalTint } from "./metal";
import { glideTo, keepPlace, opensBelow, startScroll } from "./scroll";
import capsuleUrl from "./capsule.svg";
import wordmarkUrl from "./wordmark.svg";

const Background = lazy(() => import("./Background"));
const Mark = lazy(() => import("./Mark"));

const REPO = "https://github.com/imanimal/gachamod";
const DOWNLOAD = `${REPO}/releases/latest/download/gachamod-setup.exe`;
const KOFI = "https://ko-fi.com/aanimal";
const KOFI_TIERS = "https://ko-fi.com/aanimal/tiers";
const SUPPORTERS_URL = "https://raw.githubusercontent.com/imanimal/gachamod/main/curated/supporters.json";

// Shown until the GitHub API answers (and for good if it can't be reached).
const FALLBACK_RELEASE = { version: "1.0.0-alpha.2", date: "2026-12-07", sizeMb: 23 };

const shots = import.meta.glob<string>("./shots/*.webp", { eager: true, import: "default" });
const clips = import.meta.glob<string>("./clips/*.mp4", { eager: true, import: "default" });
const posters = import.meta.glob<string>("./clips/*.webp", { eager: true, import: "default" });
const icons = import.meta.glob<string>("./icons/*.webp", { eager: true, import: "default" });
const shot = (name: string): string | undefined => shots[`./shots/${name}.webp`];
const icon = (id: string): string | undefined => icons[`./icons/${id}.webp`];
const clip = (name: string): string | undefined => clips[`./clips/${name}.mp4`];
const poster = (name: string): string | undefined => posters[`./clips/${name}.webp`] ?? shot(name);

const storage = {
  get(k: string) { try { return localStorage.getItem(k); } catch { return null; } },
  set(k: string, v: string) { try { localStorage.setItem(k, v); } catch { /* private window: the choice lasts this visit */ } },
};

const vars = (o: Record<string, string | number>) => o as CSSProperties;
const reducedMotion = () => { try { return matchMedia("(prefers-reduced-motion: reduce)").matches; } catch { return false; } };

// Each word slides up out of its own mask.
function Words({ text, from = 0 }: { text: string; from?: number }) {
  return <>{text.split(" ").map((w, i) => (
    <Fragment key={i}><span className="w"><span style={vars({ "--i": i + from })}>{w}</span></span>{" "}</Fragment>
  ))}</>;
}

// The download button, in the logo's liquid metal (drawn by metal.ts): an outline in the theme's colour that fills
// with silver metal from under the pointer, swells under it, and ripples from a press. With effects off, or without
// WebGL, it's a plain outline that turns silver. With `metal`, the hero's own liquid metal (Mark.tsx) draws it
// instead, as part of the same surface as the drop that follows the pointer.
function MetalButton({ href, children, small, live, metal: pour, onClick }: { href: string; children: ReactNode; small?: boolean; live: boolean; metal?: boolean; onClick?: () => void }) {
  const host = useRef<HTMLAnchorElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => (live ? metal(canvas.current!, host.current!) ?? undefined : undefined), [live]);
  return (
    <a ref={host} className={`mbtn${small ? " sm" : ""}`} href={href} onClick={onClick} data-metal={pour ? "button" : undefined}>
      <canvas ref={canvas} className="mbtn-metal" aria-hidden="true" />
      <span className="mbtn-label">{children}</span>
    </a>
  );
}

// A feature's video: plays from the start each time it comes into view, stops when it leaves. Until the clip exists
// (or with reduced motion) the still shows.
function Clip({ name, alt }: { name: string; alt: string }) {
  const v = useRef<HTMLVideoElement>(null);
  const src = clip(name), still = poster(name);
  const calm = useMemo(reducedMotion, []);
  useEffect(() => {
    const el = v.current;
    if (!el || calm) return;
    const io = new IntersectionObserver(([e]) => {
      if (e.isIntersecting) { el.currentTime = 0; el.play().catch(() => { /* the poster stays */ }); } else el.pause();
    }, { threshold: 0.45 });
    io.observe(el);
    return () => io.disconnect();
  }, [src, calm]);
  if (!src) return still ? <img className="media" src={still} alt={alt} loading="lazy" decoding="async" /> : <div className="media media-empty">{alt}</div>;
  return (
    <video ref={v} className="media" muted loop playsInline preload="metadata" poster={still} aria-label={alt} controls={calm}>
      <source src={src} type="video/mp4" />
    </video>
  );
}

const GAMES: { id: string; name: string }[] = [
  ...LOOKS.map((l) => ({ id: l.id, name: l.name })),
  { id: "pgr", name: "Punishing: Gray Raven" },
  { id: "idv", name: "Identity V" },
];

// The cards act out what the video shows, on a loop. They're pictures, so screen readers skip them.
const FixCard = (
  <div className="card" aria-hidden="true">
    <div className="code">
      <span className="code-file">Miyabi.ini</span>
      <span className="old">hash = 4d1e7a90</span>
      <span className="new">hash = 9b23c6f1</span>
    </div>
    <span className="swap">
      <span className="status wait now">Outdated</span>
      <span className="status ok later">Fixed</span>
    </span>
  </div>
);

const KeyCard = (
  <div className="card card-keys" aria-hidden="true">
    <kbd className="key">F7</kbd>
    <span className="card-arrow" />
    <span className="card-big">Skin menu</span>
  </div>
);

const MoveCard = (
  <div className="card card-move" aria-hidden="true">
    <span className="tick" />
    <span><b>14 mods</b> and <b>3 presets</b> brought in</span>
  </div>
);

// Each feature screen has its own shape, so the page doesn't zigzag: text beside the video, the video wide under its
// headline, or the video first.
interface Feature { id: string; layout: "side" | "wide" | "flip"; title: string; line: string; clip: string; alt: string; card: ReactNode }

const FEATURES: Feature[] = [
  { id: "updates", layout: "side", title: "Fixes mods after updates",
    line: "When a patch breaks your skins, it finds them and swaps in the new hashes.",
    clip: "fixes", alt: "Mods, Problems: broken mods getting fixed one click at a time", card: FixCard },
  { id: "in-game", layout: "wide", title: "Swap skins mid-game",
    line: "Press F7 in game and pick a skin. It changes without a reload.",
    clip: "ingame", alt: "The skin menu over the game, with a new skin being picked", card: KeyCard },
  { id: "switching", layout: "flip", title: "Bring your mods with you",
    line: "Coming from JASM, XXMM, or another manager? Your mods and presets come over in one click.",
    clip: "migrate", alt: "Settings, Mods from other managers, bringing in a library", card: MoveCard },
];

const TILES: { title: string; line: string; img: string }[] = [
  { title: "GameBanana in the app", line: "Browse, preview, and install without a browser.", img: "browse" },
  { title: "Profiles", line: "Save a set of skins and switch in one click.", img: "profiles" },
  { title: "Every key in one list", line: "F8 shows the toggle keys of every mod that's on.", img: "keys" },
  { title: "Storage", line: "See what takes space and clear out duplicates.", img: "storage" },
];

const CHIPS = [
  "Sets up XXMI for you", "Works with a controller", "Undo for almost everything", "Removed mods go to a trash",
  "Hide or blur adult mods", "Share your library as a file", "Shows which mods have updates", "Updates itself, signed",
  "English, 简体中文, Español, Português, Русский",
];

const FAQ: { id: string; q: string; a: ReactNode }[] = [
  { id: "faq-ban", q: "Can I get banned?",
    a: "Mods break every one of these games' terms, so there's always some risk, whatever manager you use. gachamod loads mods through XXMI like the others. Genshin kicks players whose XXMI uses its stock loader, so gachamod warns you before you play it." },
  { id: "faq-smartscreen", q: "Windows says it protected my PC",
    a: "The installer isn't signed yet. Click More info, then Run anyway. Updates after that are signed." },
  { id: "faq-antivirus", q: "My antivirus deleted d3d11.dll",
    a: "That's XXMI's loader. It hooks into the game's graphics the way some malware does, so Defender sometimes flags it. XXMI's GitHub page explains it." },
  { id: "faq-xxmi", q: "Do I need XXMI?",
    a: "For the HoYoverse games, Wuthering Waves and Endfield, yes, and gachamod can install it for you. Punishing: Gray Raven and Identity V use their own loader." },
  { id: "faq-free", q: "Is it free?",
    a: <>Yes, with no ads and nothing locked. You can tip on <a href={KOFI}>Ko-fi</a> if you want to.</> },
  { id: "faq-sends", q: "What does it send?",
    a: "Usage counts and crash reports, and you can turn both off. It never uploads your mods." },
  { id: "faq-os", q: "Mac or Linux?", a: "Windows 10 and 11 only for now." },
  { id: "faq-source", q: "Where's the source?",
    a: <>On <a href={REPO}>GitHub</a>. You can share it as long as it&apos;s unchanged (CC BY-ND 4.0).</> },
];

interface Release { version: string; date: string; sizeMb: number }

function useRelease(): Release {
  const [rel, setRel] = useState<Release>(FALLBACK_RELEASE);
  useEffect(() => {
    const ctl = new AbortController();
    const timer = setTimeout(() => ctl.abort(), 6000);
    fetch("https://api.github.com/repos/imanimal/gachamod/releases/latest", { signal: ctl.signal })
      .then((r) => (r.ok ? r.json() : Promise.reject()))
      .then((j) => {
        const exe = (j.assets ?? []).find((a: { name: string }) => a.name === "gachamod-setup.exe");
        setRel({
          version: String(j.tag_name ?? "").replace(/^v/, "") || FALLBACK_RELEASE.version,
          date: String(j.published_at ?? "").slice(0, 10) || FALLBACK_RELEASE.date,
          sizeMb: exe ? Math.round(exe.size / 1e6) : FALLBACK_RELEASE.sizeMb,
        });
      })
      .catch(() => { /* keep the fallback */ })
      .finally(() => clearTimeout(timer));
    return () => { clearTimeout(timer); ctl.abort(); };
  }, []);
  return rel;
}

function useSupporters() {
  const [list, setList] = useState<{ name: string; link?: string }[]>([]);
  useEffect(() => {
    fetch(SUPPORTERS_URL).then((r) => (r.ok ? r.json() : Promise.reject()))
      .then((j) => setList(Array.isArray(j.supporters) ? j.supporters : []))
      .catch(() => setList([]));
  }, []);
  return list;
}

export default function App() {
  const reduced = useMemo(reducedMotion, []);
  const [fx, setFx] = useState(() => { const s = storage.get("fx"); return s ? s === "on" : !reduced; });
  // The mercury pour plays once, on a page opened at the top with effects on.
  const intro = useMemo(() => fx && !reduced && !location.hash && !opensBelow, []); // eslint-disable-line react-hooks/exhaustive-deps
  const [look, setLook] = useState<Look>(DEFAULT_LOOK);
  const [downloading, setDownloading] = useState(false);
  const hero = useRef<HTMLElement>(null);
  const markBox = useRef<HTMLDivElement>(null);
  const rel = useRelease();
  const supporters = useSupporters();

  useEffect(() => {
    const r = document.documentElement.style;
    r.setProperty("--accent", look.accent);
    r.setProperty("--on-accent", look.onAccent);
    r.setProperty("--lid", look.lid);
    setMetalTint(look.lid);
  }, [look]);

  // A refresh opens on the screen you were on (scroll.ts); a new visit opens at the top. A link from elsewhere to a
  // part of the page opens there once, and the address loses the # so a refresh doesn't jump back to it.
  useEffect(() => {
    const id = location.hash.slice(1);
    const el = id ? document.getElementById(id) : null;
    if (el) { if (el instanceof HTMLDetailsElement) el.open = true; el.scrollIntoView(); }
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

  // The page opens on the logo alone (html.opening, set in main.tsx). The rest comes in on the beat the lid pops: the
  // background blooms, the headline rises, the buttons drop in, then the nav. Without the pour that happens once the
  // page has painted, and if the logo never gets drawn, after three seconds anyway.
  const [opened, setOpened] = useState(false);
  const open = () => setOpened(true);
  useEffect(() => {
    let id = 0;
    const late = setTimeout(open, intro ? 3200 : 0);
    if (!intro) id = requestAnimationFrame(() => { id = requestAnimationFrame(open); });
    return () => { cancelAnimationFrame(id); clearTimeout(late); };
  }, [intro]);
  useEffect(() => {
    if (!opened) return;
    document.documentElement.classList.remove("opening");
    hero.current?.classList.add("in");
  }, [opened]);

  // Everything else plays in as it comes into view.
  useEffect(() => {
    const io = new IntersectionObserver((es) => es.forEach((e) => {
      if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); }
    }), { threshold: 0.25 });
    document.querySelectorAll("[data-reveal]").forEach((el) => io.observe(el));
    return () => io.disconnect();
  }, []);
  // the page moving itself and the floating layers are effects the nav's switch turns off (scroll.ts)
  useEffect(() => (fx ? startScroll() : undefined), [fx]);

  const toggleFx = () => setFx((v) => { storage.set("fx", v ? "off" : "on"); return !v; });
  const onDownload = () => setDownloading(true);
  const fxTip = fx ? "Turn off the moving background and the liquid logo" : "Turn on the moving background and the liquid logo";
  const themeShot = (l: Look) => shot(l.id === "default" ? "theme-default" : `theme-${l.id}`);

  return (
    <>
      <LensFilter />

      <header className="nav-wrap">
        <nav className="nav" aria-label="Main">
          <a className="brand" href="#top" title="Back to the top">
            <img src={wordmarkUrl} alt="gachamod" width={108} height={24} />
          </a>
          <div className="nav-links">
            <a href="#updates">Features</a>
            <a href="#themes">Themes</a>
            <a href="#faq">FAQ</a>
            <a href="#support">Support</a>
          </div>
          <a className="icon-btn" href={REPO} title="gachamod on GitHub" aria-label="gachamod on GitHub">
            <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path fill="currentColor" d="M12 .5a11.5 11.5 0 0 0-3.64 22.41c.58.1.79-.25.79-.56v-2c-3.2.7-3.88-1.37-3.88-1.37-.53-1.34-1.29-1.7-1.29-1.7-1.05-.71.08-.7.08-.7 1.16.08 1.77 1.2 1.77 1.2 1.03 1.77 2.71 1.26 3.37.96.1-.75.4-1.26.73-1.55-2.55-.29-5.24-1.28-5.24-5.69 0-1.26.45-2.28 1.19-3.09-.12-.29-.52-1.46.11-3.05 0 0 .97-.31 3.17 1.18a11 11 0 0 1 5.78 0c2.2-1.49 3.17-1.18 3.17-1.18.63 1.59.23 2.76.11 3.05.74.81 1.19 1.83 1.19 3.09 0 4.42-2.69 5.39-5.26 5.68.41.36.78 1.06.78 2.14v3.17c0 .31.21.67.8.56A11.5 11.5 0 0 0 12 .5Z"/></svg>
          </a>
          <button type="button" className="icon-btn" onClick={toggleFx} aria-pressed={fx} title={fxTip} aria-label={fxTip}>
            <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path fill="currentColor" d="M12 2l1.8 6.2L20 10l-6.2 1.8L12 18l-1.8-6.2L4 10l6.2-1.8zM19 15l.9 2.1L22 18l-2.1.9L19 21l-.9-2.1L16 18l2.1-.9z" opacity={fx ? 1 : 0.45}/></svg>
          </button>
          <MetalButton href={DOWNLOAD} onClick={onDownload} live={fx} small>Download</MetalButton>
        </nav>
      </header>

      <main>
        <div className="run">
          <div className="run-bg" aria-hidden="true">
            {fx && <Suspense fallback={null}><div className="bg-in"><Background look={look} /></div></Suspense>}
            <div className="scrim" />
            <div className="dim" />
          </div>

          {/* The liquid metal covers the hero, behind its text (Mark.tsx); text marked "ink" turns dark over it. */}
          <section ref={hero} className="screen hero" id="top">
            {fx && <Suspense fallback={null}><Mark tint={look.lid} intro={intro} anchor={markBox} onOpen={open} /></Suspense>}
            <div className="hero-text">
              <h1 className="display ink"><Words text="The mod manager for gacha games" /></h1>
              <p className="lede ink" data-rise style={vars({ "--i": 6 })}>Install skins in one click, and fix them when a patch breaks them.</p>
              <div className="cta">
                <span className="cta-item ink" data-pop style={vars({ "--i": 8 })}>
                  <MetalButton href={DOWNLOAD} onClick={onDownload} live={fx} metal>Download for Windows</MetalButton>
                </span>
                <span className="cta-item ink" data-pop style={vars({ "--i": 8.6 })}>
                  <a className="text-link" href="#faq-ban" data-metal="pill">Is it safe?</a>
                </span>
              </div>
              <p className="meta ink" data-rise style={vars({ "--i": 10 })}>v{rel.version} · Windows 10 and 11 · {rel.sizeMb} MB · Free</p>
              <ul className="games" aria-label="Games it works with">
                {GAMES.map((g, i) => (
                  <li key={g.id} data-drop data-metal="icon" data-name={g.name} style={vars({ "--i": 11 + i * 0.7 })}>
                    <img src={icon(g.id)} alt={g.name} width={44} height={44} decoding="async" />
                  </li>
                ))}
              </ul>
            </div>
            <div ref={markBox} className="hero-mark">
              {!fx && <img className="mark-still" src={capsuleUrl} alt="" />}
            </div>
          </section>

          {FEATURES.map((f) => (
            <section key={f.id} className={`screen feature ${f.layout}`} id={f.id} data-reveal>
              <div className="feature-text">
                <h2 className="display"><Words text={f.title} /></h2>
                <p className="line" data-rise style={vars({ "--i": 5 })}>{f.line}</p>
              </div>
              <div className="feature-media">
                <div className="frame"><Clip name={f.clip} alt={f.alt} /></div>
                {f.card}
              </div>
            </section>
          ))}

          <section className="screen feature side" id="themes" data-reveal>
            <div className="feature-text">
              <h2 className="display"><Words text="Looks like your game" /></h2>
              <p className="line" data-rise style={vars({ "--i": 5 })}>Each game has a theme that matches its menus. Pick one:</p>
              <div className="picks" role="group" aria-label="Game themes">
                {[DEFAULT_LOOK, ...LOOKS].map((l, i) => (
                  <button key={l.id} type="button" className={`pick${look.id === l.id ? " on" : ""}`} aria-pressed={look.id === l.id}
                    data-drop style={vars({ "--i": 6 + i * 0.6 })} onClick={() => setLook(l)}
                    title={l.id === "default" ? "Show the Default theme" : `Show the ${l.name} theme`}
                    aria-label={l.id === "default" ? "Default" : l.name}>
                    <img className={l.id === "default" ? "own" : undefined} src={l.id === "default" ? capsuleUrl : icon(l.id)} alt="" width={52} height={52} />
                  </button>
                ))}
              </div>
              <p className="pick-name" aria-live="polite">{look.id === "default" ? "Default" : look.name}</p>
            </div>
            <div className="feature-media">
              <div className="frame stack">
                {[DEFAULT_LOOK, ...LOOKS].map((l) => {
                  const src = themeShot(l);
                  return src && <img key={l.id} className={`media${look.id === l.id ? " on" : ""}`} src={src} loading="lazy" decoding="async"
                    alt={look.id === l.id ? `gachamod in the ${l.id === "default" ? "Default" : l.name} theme` : ""} />;
                })}
              </div>
            </div>
          </section>

          <section className="screen more" id="more" data-reveal>
            <h2 className="display small"><Words text="And the rest of it" /></h2>
            <ul className="tiles">
              {TILES.map((t) => {
                const src = poster(t.img);
                return (
                  <li key={t.title} className="tile">
                    {clip(t.img)
                      ? <span className="tile-img"><Clip name={t.img} alt={t.title} /></span>
                      : src && <span className="tile-img"><img src={src} alt="" loading="lazy" decoding="async" /></span>}
                    <b>{t.title}</b>
                    <span>{t.line}</span>
                  </li>
                );
              })}
            </ul>
            <ul className="chips">
              {CHIPS.map((c) => <li key={c}>{c}</li>)}
            </ul>
          </section>

          <section className="screen get" id="download" data-reveal>
            <h2 className="display huge"><Words text="Get gachamod" /></h2>
            <div className="cta" data-pop style={vars({ "--i": 3 })}>
              <MetalButton href={DOWNLOAD} onClick={onDownload} live={fx}>Download for Windows</MetalButton>
              <a className="text-link" href={`${REPO}/releases`}>Release notes</a>
            </div>
            <p className="meta" data-rise style={vars({ "--i": 4 })}>v{rel.version}, {rel.date} · Windows 10 and 11 · {rel.sizeMb} MB · Free, no ads</p>
          </section>
        </div>

        <div className="rest">
          <section id="files" className="wrap section files" data-reveal>
            <div className="files-text">
              <h2 className="display small"><Words text="What it does to your files" /></h2>
              <ul className="never">
                <li>Turning a mod off renames its folder, the way 3DMigoto expects.</li>
                <li>Removed mods go to a trash folder, not the bin.</li>
                <li>It backs up an .ini before it edits one.</li>
                <li>It never touches the game&apos;s own files.</li>
              </ul>
            </div>
            <div data-rise style={vars({ "--i": 3 })}><LensPanel /></div>
          </section>

          <section id="faq" className="wrap section" data-reveal>
            <h2 className="display small"><Words text="Questions" /></h2>
            <div className="faq">
              {FAQ.map((f) => (
                <details key={f.id} id={f.id}>
                  <summary>{f.q}</summary>
                  <p>{f.a}</p>
                </details>
              ))}
            </div>
          </section>

          <section id="support" className="wrap section support" data-reveal>
            <h2 className="display small"><Words text="Keep it going" /></h2>
            <p data-rise style={vars({ "--i": 3 })}>I make gachamod on my own and it stays free. Members ($3 a month) get their name in the app and on this page, and I read their requests first.</p>
            <div className="cta" data-rise style={vars({ "--i": 4 })}>
              <a className="gbtn solid" href={KOFI_TIERS}>Join on Ko-fi</a>
              <a className="gbtn" href={KOFI}>Leave a tip</a>
            </div>
            {supporters.length > 0 && (
              <ul className="supporters">
                {supporters.map((s) => <li key={s.name}>{s.link ? <a href={s.link}>{s.name}</a> : s.name}</li>)}
              </ul>
            )}
          </section>

          <footer className="wrap footer">
            <img src={wordmarkUrl} alt="gachamod" width={90} height={20} />
            <a href={REPO}>GitHub</a>
            <a href={KOFI}>Ko-fi</a>
            <span>Licence CC BY-ND 4.0</span>
            <span>Not affiliated with HoYoverse, Kuro Games, Hypergryph, or NetEase.</span>
          </footer>
        </div>
      </main>

      {downloading && (
        <aside className="dl-toast" role="status">
          <button type="button" className="icon-btn close" onClick={() => setDownloading(false)} title="Close" aria-label="Close">×</button>
          <b>Downloading gachamod</b>
          <p>If Windows says it protected your PC, click More info, then Run anyway.</p>
          <p className="hint">It&apos;s free. <a href={KOFI}>Tips on Ko-fi</a> keep it going.</p>
        </aside>
      )}
    </>
  );
}
