// A picture of a controller with what each used button does written beside it: the buttons lit under the lines of the
// drawing, and a line from each to its word. The drawing is Xelu's (ui/padDiagrams.ts), an Xbox or a PlayStation
// controller like the connected one. A word stands beside the half its button is on. Owner: SHELL area.
import { useId, type CSSProperties } from "react";
import { stops } from "../lib/i18n";
import { isSticks, padWords, usePad, type PadButton, type PadKeys as Keys } from "../lib/pad";
import { PadKeys } from "./Pad";
import { ART, DIAGRAMS, type Placed } from "./padDiagrams";

export interface PadUse { keys: Keys; what: string }

const PLACES: Partial<Record<PadButton, Placed[]>> = { ls: ["l3"], rs: ["r3"], dpad: ["left", "up", "right", "down"], guide: [] };
/** What a button is on the picture. The whole D-pad has its line from the first of them. */
const places = (b: PadButton) => PLACES[b] ?? [b as Placed];

/** The height of a word and the space to the next, in the drawing's units, also where the picture is at its smallest. */
const GAP = 175;
/** Words as near the height of their buttons as they can be, in order and `GAP` apart. */
function spread(want: number[]): number[] {
  const piles: Array<{ at: number; n: number }> = [];
  for (const y of want) {
    let pile = { at: y, n: 1 };
    for (let up = piles.at(-1); up && pile.at - up.at < ((up.n + pile.n) / 2) * GAP; up = piles.at(-1)) {
      piles.pop();
      pile = { at: (up.at * up.n + pile.at * pile.n) / (up.n + pile.n), n: up.n + pile.n };
    }
    piles.push(pile);
  }
  return piles.flatMap(({ at, n }) => Array.from({ length: n }, (_, i) => at + (i - (n - 1) / 2) * GAP));
}

/** `off`: the controller does none of it now, so nothing is lit. */
export function PadMap({ uses, off }: { uses: PadUse[]; off?: boolean }) {
  const { kind } = usePad();
  const { size: [w, h], lit, dpad, leads, link } = DIAGRAMS[kind], art = useId();
  const used = new Set(uses.flatMap((u) => u.keys.flat()).flatMap(places));
  const shapes = off ? [] : [...used].map((b) => lit[b]);
  if (dpad && !off && places("dpad").every((b) => used.has(b))) shapes.push(dpad);
  const all = uses.map((u) => {
    const ways = [...new Set(u.keys.flat())].flatMap((b) => places(b).slice(0, 1)).map((b) => leads[b]), turn = (way: typeof link) => way[way.length - 1]!;
    // held together with one on the other half: the line goes to the first, and the word's own buttons name both
    const left = !!ways[0] && turn(ways[0])[0] < w / 2, mine = ways.filter((way) => turn(way)[0] < w / 2 === left);
    return { ...u, left, mine, y: mine.length ? mine.reduce((sum, way) => sum + turn(way)[1], 0) / mine.length : h / 2 };
  });
  const lines = uses.some((u) => u.keys.some(isSticks)) ? [link] : [];
  const side = (left: boolean) => {
    const here = all.filter((u) => u.left === left).sort((a, b) => a.y - b.y), at = spread(here.map((u) => u.y));
    here.forEach((u, i) => lines.push(...u.mine.map((way) => [...way, [left ? 0 : w, at[i]!] as const])));
    return here.map((u, i) => (
      <span key={u.what} className="padm-w" style={{ top: `${(at[i]! / h) * 100}%` }}><PadKeys keys={u.keys} quiet /><span>{u.what}</span></span>
    ));
  };
  const l = side(true), r = side(false);
  return (
    <div className={`padm${off ? " off" : ""}`} role="img" aria-label={stops(uses.map((u) => `${u.what}: ${padWords(u.keys, kind)}`))}>
      <span className="padm-l">{l}</span>
      <span className="padm-p">
        <svg className="padb padm-s" viewBox={`0 0 ${w} ${h}`} aria-hidden="true">{shapes.map((d) => <path key={d} className="padm-lit" d={d} />)}</svg>
        <span className="padm-art" style={{ "--art": `url("${ART[kind]}")` } as CSSProperties} />
        {!off && (
          <svg className="padb padm-s padm-over" viewBox={`0 0 ${w} ${h}`} aria-hidden="true">
            {/* the drawing's lines inside a lit button, in the colour that reads on it */}
            <mask id={art} style={{ maskType: "alpha" }}><image href={ART[kind]} width={w} height={h} /></mask>
            <g mask={`url(#${art})`}>{shapes.map((d) => <path key={d} className="padm-in" d={d} />)}</g>
            {lines.map((way, i) => <path key={i} className="padm-line" d={`M${way.map((p) => p.join(" ")).join("L")}`} />)}
          </svg>
        )}
      </span>
      <span className="padm-r">{r}</span>
    </div>
  );
}
