// The light over Hethereau, for the opening's city (nte.ts): the game shows its title by day, at dusk and at night. What
// decides that there isn't known; here it's the PC's clock. Every colour is [r, g, b] from 0 to 1. Owner: SHELL area.

import type { P3 } from "./flight";

export type Rgb = readonly [number, number, number];

export interface Light {
  /** What light falls on a roof, on walls that look at the viewer, and on those that look left and right. */
  top: Rgb; front: Rgb; left: Rgb; right: Rgb;
  /** The street's light on the feet of the walls. */
  street: Rgb;
  /** The air far away, at the left and the right edge of the window, where it begins (m), over how many it closes, and how
      much of the far end it takes. */
  airL: Rgb; airR: Rgb; from: number; over: number; most: number;
  /** How many windows are lit, how bright, and what the dark ones mirror. */
  lit: number; glow: number; pane: Rgb;
  /** The sky from its top to the horizon at the left, and at the right. */
  skyL: [Rgb, Rgb, Rgb]; skyR: [Rgb, Rgb, Rgb];
  cloud: [light: Rgb, shade: Rgb, strong: number];
  stars: number;
  hills: [far: Rgb, near: Rgb];
  water: Rgb;
  /** How much darker what rushes past gets. */
  dim: number;
  /** How strong the lamps and the glow round what is bright are, and the light the screen at the end of the street throws. */
  lamps: number; bloom: number; screen: number;
  leaf: Rgb; blossom: Rgb;
  /** The tower's glass: its own colour, and how much of the city it mirrors. */
  glass: Rgb; mirror: number;
  /** How dark the walls get down between the houses. */
  shade: number;
  /** The sun, where it throws shades: the way to it, its light on what faces it, what the sky gives in its shade, and how dark it gets in
      corners that see little sky. What falls on roofs and walls (`top`, `front`, `left`, `right`) is both together. */
  sun?: { to: P3; color: Rgb; sky: Rgb; corners: number };
  /** How the picture is printed: how much deeper dark gets and brighter light, how much stronger its colours, how dark the window's corners. */
  print?: readonly [number, number, number];
}

const night: Light = {
  top: [.13, .18, .27], front: [.17, .235, .345], left: [.11, .155, .24], right: [.2, .27, .39],
  street: [.62, .4, .21],
  airL: [.066, .175, .285], airR: [.078, .165, .27], from: 420, over: 1500, most: .86,
  lit: .34, glow: 1.12, pane: [.1, .17, .27],
  skyL: [[.02, .05, .098], [.035, .1, .18], [.075, .21, .34]], skyR: [[.018, .045, .09], [.04, .11, .195], [.1, .2, .315]],
  cloud: [[.12, .235, .36], [.05, .125, .215], .8],
  stars: 1,
  hills: [[.05, .125, .205], [.028, .075, .13]],
  water: [.035, .105, .185],
  lamps: 1, bloom: .7, screen: 2.6, dim: 1.5,
  leaf: [.13, .27, .235], blossom: [.5, .3, .62],
  glass: [.018, .042, .078], mirror: .62,
  shade: 0,
};

const dusk: Light = {
  top: [.66, .47, .5], front: [.47, .345, .43], left: [.34, .24, .37], right: [.98, .64, .45],
  street: [.1, .05, .03],
  airL: [.52, .31, .42], airR: [1, .66, .36], from: 330, over: 1500, most: .84,
  lit: .1, glow: 1.05, pane: [.36, .22, .3],
  skyL: [[.36, .25, .42], [.62, .4, .48], [.86, .56, .5]], skyR: [[.7, .46, .44], [.98, .72, .36], [1, .86, .5]],
  cloud: [[1, .8, .42], [.72, .46, .46], .55],
  stars: 0,
  hills: [[.6, .4, .42], [.3, .2, .3]],
  water: [.55, .4, .44],
  lamps: .25, bloom: .4, screen: 1.1, dim: 1.8,
  leaf: [.62, .62, .3], blossom: [1, .62, .86],
  glass: [.13, .08, .11], mirror: .72,
  shade: .34,
};

const SUN: NonNullable<Light["sun"]> = { to: [-.508, .743, -.435], color: [1.16, .88, .47], sky: [.48, .61, .82], corners: .36 };
/** The day's light on what the sun meets at so much of an angle. */
const by = (on: number): Rgb => [0, 1, 2].map((i) => SUN.sky[i]! + SUN.color[i]! * on) as unknown as Rgb;
const day: Light = {
  top: by(SUN.to[1]), front: by(-SUN.to[2]), left: by(-SUN.to[0]), right: by(0), sun: SUN,
  street: [0, 0, 0],
  airL: [.56, .8, .9], airR: [.6, .86, .95], from: 420, over: 2100, most: .74,
  lit: .02, glow: 1.2, pane: [.3, .42, .54],
  skyL: [[.25, .64, .88], [.48, .8, .93], [.84, .95, .98]], skyR: [[.28, .7, .92], [.54, .85, .95], [.9, .98, .99]],
  cloud: [[1, 1, 1], [.66, .81, .94], 1],
  stars: 0,
  hills: [[.42, .68, .76], [.27, .5, .4]],
  water: [.07, .46, .72],
  lamps: 0, bloom: .5, screen: .3, dim: 1.1, print: [.45, 1.08, .1],
  leaf: [.44, .64, .33], blossom: [.92, .7, .98],
  glass: [.05, .1, .16], mirror: .78,
  shade: .2,
};

/** The light at an hour of the day (0 to 24). */
export const lightAt = (hour: number): Light => (hour >= 7 && hour < 17 ? day : (hour >= 17 && hour < 19) || (hour >= 5 && hour < 7) ? dusk : night);
export const DAY = day;
export const NIGHT = night;
