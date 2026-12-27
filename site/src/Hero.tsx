import { lazy, memo, Suspense, useRef, type CSSProperties } from "react";
import Capsule from "./Capsule";
import type { Look } from "./games";
import Guard from "./Guard";
import MetalButton from "./MetalButton";
import Picker from "./Picker";
import Title from "./Title";
import { DOWNLOAD } from "./words";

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
        <Title as="h1" className="display ink" lines={["Mods for", "gacha games"]} beats={[0, 4]} data-float="1" />
        {/* the one thing to press here */}
        <span className="cta-item" data-pop data-float="1" style={beat(6)}>
          <MetalButton href={DOWNLOAD} onClick={onDownload}>Download for Windows</MetalButton>
        </span>
        <p className="meta ink" data-rise data-float="1" style={beat(8)}>Free, {sizeMb} MB, Windows 10 and 11</p>
        <Picker picked={picked} from={11} onPick={onPick} />
      </div>
      <div ref={markBox} className="hero-mark">{!live && <Capsule className="mark-still" />}</div>
    </section>
  );
});
