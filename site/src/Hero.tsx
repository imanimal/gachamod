import { lazy, memo, Suspense, useRef, type CSSProperties } from "react";
import Capsule from "./Capsule";
import type { Look } from "./games";
import Guard from "./Guard";
import MetalButton from "./MetalButton";
import Picker from "./Picker";
import { tie } from "./tie";
import Title from "./Title";
import { DOWNLOAD, LABEL, UNDER } from "./words";

const Mark = lazy(() => import("./Mark"));
// the beat something comes in on, once the lid pops (60 ms each, styles.css)
const beat = (i: number) => ({ "--i": i }) as CSSProperties;

export default memo(function Hero({ sizeMb, picked, onPick, live, intro, onOpen, onFail, onDownload }: {
  sizeMb: number; picked: Look | null; onPick: (l: Look | null) => void; live: boolean; intro: boolean; onOpen: () => void; onFail: () => void; onDownload: () => void;
}) {
  const markBox = useRef<HTMLDivElement>(null);
  return (
    <section className="screen hero" id="top" data-screen data-reveal="opening">
      {/* The liquid metal covers the hero, behind its text (Mark.tsx); text marked "ink" turns dark over it. The text
          floats part by part, not as one box, which would keep the ink from blending with the metal. */}
      {live && <Guard onFail={onFail}><Suspense fallback={null}><Mark intro={intro} anchor={markBox} onOpen={onOpen} onFail={onFail} /></Suspense></Guard>}
      <div className="hero-text">
        <p className="label ink" data-rise data-float="1" style={beat(0)}>{LABEL}</p>
        {/* six beats, with a rest between the two sentences */}
        <Title as="h1" className="display ink" lines={["Mods for", "gacha games"]} beats={[0, 4]} data-float="1" />
        <p className="lede ink" data-rise data-float="1" style={beat(6)}>{tie(UNDER)}</p>
        <div className="cta">
          <span className="cta-item ink" data-pop data-float="1" style={beat(8)}>
            <MetalButton href={DOWNLOAD} onClick={onDownload} live={live} inHero>Download for Windows</MetalButton>
          </span>
          <span className="cta-item ink" data-pop data-float="1" style={beat(8.6)}>
            <a className="text-link" href="#safe" data-metal="pill">Is it safe?</a>
          </span>
        </div>
        <p className="meta ink" data-rise data-float="1" style={beat(10)}>Free, {sizeMb} MB, for Windows 10 and 11. Runs on XXMI, which gets installed for&nbsp;you.</p>
        <Picker picked={picked} from={11} onPick={onPick} />
      </div>
      <div ref={markBox} className="hero-mark">{!live && <Capsule className="mark-still" />}</div>
    </section>
  );
});
