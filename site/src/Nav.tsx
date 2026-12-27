import MetalButton from "./MetalButton";
import Out from "./Out";
import { DOWNLOAD, REPO } from "./words";
import wordmarkUrl from "./wordmark.svg";

/** The top bar, and how it behaves on the way down the page: hideBar in scroll.ts, html.bar-clear and html.bar-away in styles.css. `fx`: whether effects are on; without `onFx` there's no switch. */
export default function Nav({ fx, onFx, onDownload }: { fx: boolean; onFx?: () => void; onDownload: () => void }) {
  return (
    <header className="nav-wrap">
      <nav className="nav" aria-label="Main">
        <a className="brand" data-metal="bar" href="#top" title="Back to the top"><img src={wordmarkUrl} alt="gachamod" width={108} height={24} /></a>
        <div className="nav-links">
          <a data-metal="bar" href="#themes">Themes</a>
          <a data-metal="bar" href="#features">Features</a>
          <a data-metal="bar" href="#start">Get started</a>
          <a data-metal="bar" href="#safe">Before you install</a>
          <a data-metal="bar" href="#faq">FAQ</a>
          <a data-metal="bar" href="#support">Support</a>
        </div>
        <Out className="icon-btn" data-metal="button" href={REPO} title="gachamod on GitHub">
          <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path fill="currentColor" d="M12 .5a11.5 11.5 0 0 0-3.64 22.41c.58.1.79-.25.79-.56v-2c-3.2.7-3.88-1.37-3.88-1.37-.53-1.34-1.29-1.7-1.29-1.7-1.05-.71.08-.7.08-.7 1.16.08 1.77 1.2 1.77 1.2 1.03 1.77 2.71 1.26 3.37.96.1-.75.4-1.26.73-1.55-2.55-.29-5.24-1.28-5.24-5.69 0-1.26.45-2.28 1.19-3.09-.12-.29-.52-1.46.11-3.05 0 0 .97-.31 3.17 1.18a11 11 0 0 1 5.78 0c2.2-1.49 3.17-1.18 3.17-1.18.63 1.59.23 2.76.11 3.05.74.81 1.19 1.83 1.19 3.09 0 4.42-2.69 5.39-5.26 5.68.41.36.78 1.06.78 2.14v3.17c0 .31.21.67.8.56A11.5 11.5 0 0 0 12 .5Z" /></svg>
          <span className="sr">gachamod on GitHub</span>
        </Out>
        {onFx && <button type="button" className="icon-btn" data-metal="button" onClick={onFx} aria-pressed={fx} aria-label="Moving background and liquid logo"
          title={fx ? "Turn off the moving background and the liquid logo" : "Turn on the moving background and the liquid logo"}>
          <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path fill="currentColor" d="M12 2l1.8 6.2L20 10l-6.2 1.8L12 18l-1.8-6.2L4 10l6.2-1.8zM19 15l.9 2.1L22 18l-2.1.9L19 21l-.9-2.1L16 18l2.1-.9z" opacity={fx ? 1 : 0.45} /></svg>
        </button>}
        <MetalButton href={DOWNLOAD} onClick={onDownload} small>Download</MetalButton>
      </nav>
    </header>
  );
}
