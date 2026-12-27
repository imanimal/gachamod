import { useEffect, useRef, type CSSProperties, type ReactNode } from "react";
import { watch } from "./arrive";

// The cards on the pictures act out what the clip shows, on a loop while they're in view. They're pictures too, so screen
// readers skip them. What they say is what that game's clip shows (scripts/clips.mjs): the first mod that's broken, and the
// manager that's brought in.
const BROKEN: Record<string, string> = { gi: "Arlecchino", hsr: "Firefly", zzz: "Dialyn", ww: "Carlotta", ef: "ChenQianyu", default: "Dialyn" };
// (these games' mods are .pak files: the one that's only partly there)
const CUT: Record<string, string> = { sp: "Cinderella", nte: "Akane" };
const BROUGHT: Record<string, [mods: number, presets: number]> = { gi: [31, 4], zzz: [14, 3], sp: [5, 2], nte: [12, 0], default: [14, 3] };

const ACTS: Record<string, (game: string) => ReactNode> = {
  fix: (game) => (
    <>
      {CUT[game] ? <span className="ini"><small>{CUT[game]}.ucas</small><span className="was">only partly there</span><span className="is">downloaded again</span></span>
        : <span className="ini"><small>{BROKEN[game]}.ini</small><span className="was">hash = 4d1e7a90</span><span className="is">hash = 9b23c6f1</span></span>}
      <span className="turn"><span className="outdated">{CUT[game] ? "Broken" : "Outdated"}</span><span className="fixed">Fixed</span></span>
    </>
  ),
  swap: () => <><kbd>F7</kbd><span className="leads" /><span className="opens">Skin menu</span></>,
  move: (game) => <><span className="tick" /><span><b>{BROUGHT[game][0]} mods</b>{BROUGHT[game][1] > 0 && <> and <b>{BROUGHT[game][1]} presets</b></>} brought in</span></>,
};

/** `still`: it shows how it ends, and nothing moves. */
export default function Act({ card, game, still }: { card: string; game: string; still: boolean }) {
  const box = useRef<HTMLDivElement>(null), act = ACTS[card];
  useEffect(() => {
    const el = box.current;
    if (!el || still) return;
    const stop = watch([el], (e) => el.classList.toggle("acts", e.isIntersecting), { landed: true });
    return () => { stop(); el.classList.remove("acts"); };
  }, [still]);
  if (!act) return null;
  return <div ref={box} className={`act act-${card}`} data-float="3" aria-hidden="true"><div data-pop style={{ "--i": 9 } as CSSProperties}>{act(game)}</div></div>;
}
