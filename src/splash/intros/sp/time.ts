// When things happen in Silver Palace's opening, in real ms on the screen. It is one movement: the sun draws in what is round it as it
// rises, the silver it has drunk runs down from it, hits the city, and the ring of that blow runs out over the ground, stands up and goes
// over the window. Every part goes by the curves here, so each follows from the one before. Owner: SHELL area.
import { pulled, smooth, span, sprung } from "./brush";

/** The shell plays an opening a quarter faster than written (splash.ts RATE), so this many of its ms are one on the screen. */
export const FAST = 1.25;
export const END = 1168;

/** The first silver lets go of the neck, and is down at the city. */
export const FALL = 240, HIT = 505;

/** The sun's way from the middle (0) to the top (1): fastest at 280, and at rest before the wave comes. */
export const rise = (t: number) => pulled(4, t / 84 + (Math.max(0, t) / 390) ** 4);
/** Its size from the small sun's to the big one's, in equal steps of size. It's whole when the silver hits, for the sheets that are as large
 *  as they are painted from then on cost next to nothing. */
export const grow = (t: number) => (t >= HIT ? 1 : pulled(4, t / 86 + (Math.max(0, t) / 345) ** 4));
/** How much the sun has drunk of what is round it (flow.ts `dist`): it starts from a full stop and then draws steadily. 1 is all there is in
 *  the window at first, the rest comes in from outside. */
const PULL = .0061, FROM = 172, SOFT = 45, soft = (x: number) => Math.log(1 + Math.exp(x));
export const drink = (t: number) => (t <= 0 ? 0 : PULL * SOFT * (soft((t - FROM) / SOFT) - soft(-FROM / SOFT) - t / SOFT / (1 + Math.exp(FROM / SOFT))));
/** By now all of it is drunk. */
export const DRUNK = 497;
/** The silver that comes out under the sun: how much of the wings and the neck is there. */
export const silver = (t: number) => pulled(3, (t - 70) / 56);
/** How far a lock of the wings has opened, at `s` along it (0 its root, 1 its tip): the ones that go up (`out` 1) first, the lower edge last,
 *  each tip after its root, and they swing a little too far. The left wing goes first. */
export const unfold = (t: number, s: number, out: number, side: number) => 1 - (1 - sprung((t - 224 - 11 * side + 104 * out - 92 * s) / 60, 1.05)) * (1 - smooth(span(t, 400, HIT)));

/** What the blow does to the whole picture: it drops at once and comes back, as a part of its first way. */
export const jolt = (t: number) => (t <= HIT || t > HIT + 115 ? 0 : (1 - (t - HIT) / 115) ** 2);
/** How bright its light is. */
export const flash = (t: number) => (t <= HIT || t > HIT + 190 ? 0 : (1 - (t - HIT) / 190) ** 3);
/** From 0 to 1, fast at once and then ever slower: what answers the blow, `late` ms after it, for `long` ms. */
export const answer = (t: number, late: number, long: number) => { const p = (t - HIT - late) / long; return p <= 0 ? 0 : p >= 1 ? 1 : 1 - (1 - p) ** 3; };

/** The ring at the window's foot starts to stand up and opens the window. */
export const OPEN = 645;
/** How far the ring on the ground has run, 0 to 1. */
export const ring = (t: number) => (t <= HIT ? 0 : 1 - Math.exp(-(t - HIT) / 60));
/** How far the wave is up, 0 to 1. It's fastest in the window's middle and leaves it slowly. */
export const wave = (t: number) => pulled(3, (t - OPEN) / 58);
/** How fast it goes, 1 at its fastest. */
export const rush = (t: number) => { const x = Math.max(0, t - OPEN) / 58; return (x / 2) ** 2 * Math.exp(2 - x); };
/** How far the app still is from its place, 1 to 0: the wave lifts it, and it comes to rest after everything else. */
export const lift = (t: number) => { const x = Math.max(0, t - OPEN) / 135; return (1 + x) * Math.exp(-x) * (1 - span(t, OPEN, END) ** 4) ** 2; };
