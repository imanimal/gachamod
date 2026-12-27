import { useState, type CSSProperties } from "react";
import Capsule from "./Capsule";
import { DEFAULT_LOOK, PICKS, type Look } from "./games";
import { icons } from "./pictures";

const beat = (i: number) => ({ "--i": i }) as CSSProperties;

/** The hero's games, as buttons, and the name of the one you point at or picked. The picked one colours the whole page, and
 *  pressing it again goes back to gachamod's own look. Each drops in by itself (`from`: the first one's beat), and the
 *  hero's liquid metal is the ring round the picked one, and wells up round the one you point at (Mark.tsx). */
export default function Picker({ picked, from, onPick }: { picked: Look | null; from: number; onPick: (l: Look | null) => void }) {
  const [pointed, setPointed] = useState<Look | null>(null);
  const named = pointed ?? picked;
  return (
    <div className="hero-pick" data-float="1">
      <div className="picker" role="group" aria-label="Pick your game">
        {PICKS.map((l, i) => (
          <span key={l.id} data-drop style={beat(from + i * 0.7)}>
            <button type="button" className={l === picked ? "pick on" : "pick"} aria-pressed={l === picked} aria-label={l.name}
              data-metal="icon" data-plain={l === DEFAULT_LOOK ? "" : undefined} onClick={() => onPick(l === picked ? null : l)} onPointerEnter={() => setPointed(l)} onPointerLeave={() => setPointed(null)}>
              {l === DEFAULT_LOOK ? <span className="pick-own" style={{ "--lid": l.lid } as CSSProperties}><Capsule /></span> : <img src={icons[l.id]} alt="" width={48} height={48} decoding="async" draggable={false} />}
            </button>
          </span>
        ))}
      </div>
      <p className="pick-name" data-rise style={beat(from + PICKS.length * 0.7)}>{named?.name ?? "\u00a0"}</p>
    </div>
  );
}
