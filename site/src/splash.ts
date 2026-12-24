// The drop that falls out of a picked game (Mark.tsx) hits the bottom of the window and splashes: a crown where it hits, a wave
// that runs out to both edges, swells up against them and comes back a little, and drops that are thrown up and fall back. Then
// it settles into a thin line along the edge, stays a moment, and sinks away.
// Everything here is in pixels of a window 632 high, from where the drop hit, y up.

const JETS = 4, BITS = 10;
export const SPLASH = /* glsl */ `
uniform vec4 uSplash;     // where the drop hit, how far the wave has run, and how high its crest is
uniform vec4 uPuddle;     // the layer behind it: how deep, how high it ripples; and how far off the window's left and right edges are
uniform vec2 uWet;        // how far out the layer reaches, and pixels per unit here
uniform vec4 uJets[${JETS}];  // the crown: foot, tip
uniform float uJetR[${JETS}]; // and how thick
uniform vec3 uBits[${BITS}];  // the drops: where, how thick
float swells(float far) {
  float b = uSplash.z - far, wide = b < 0.0 ? 34.0 : 80.0;
  return uSplash.w * exp(-b * b / (wide * wide)) + uPuddle.y * (1.0 - cos(b * 0.052)) * smoothstep(20.0, 130.0, b) * exp(-max(b, 0.0) / 340.0);
}
// how high the metal stands at x
float puddle(float x) {
  float h = swells(abs(x)) + 0.62 * (swells(abs(x + 2.0 * uPuddle.z)) + swells(abs(x - 2.0 * uPuddle.w)));
  return h * (1.0 + 0.17 * sin(x * 0.019 + 1.0) + 0.1 * sin(x * 0.043 + 2.0)) + (uPuddle.x + 4.0) * smoothstep(-40.0, 50.0, uWet.x - abs(x)) - 4.0;
}
float puddleD(vec2 w) {
  if (uWet.x <= 0.0) return 9.0;
  vec2 p = (w - uSplash.xy) * uWet.y;
  if (p.y > 210.0) return 9.0;
  float h = puddle(p.x), rise = (puddle(p.x + 2.0) - h) * 0.5, d = (p.y - h) / sqrt(1.0 + rise * rise);
  for (int i = 0; i < ${JETS}; i++) {
    if (uJetR[i] < 0.5) continue;
    vec2 a = p - uJets[i].xy, b = uJets[i].zw - uJets[i].xy;
    float k = clamp(dot(a, b) / max(dot(b, b), 0.01), 0.0, 1.0);
    d = smin(d, length(a - b * k) - uJetR[i] * mix(1.35, 0.6, k), 20.0);
  }
  for (int i = 0; i < ${BITS}; i++) if (uBits[i].z > 0.3) d = smin(d, length(p - uBits[i].xy) - uBits[i].z, 7.0);
  return d / uWet.y;
}`;

const ease = (a: number, b: number, x: number) => { const k = Math.max(0, Math.min(1, (x - a) / (b - a))); return k * k * (3 - 2 * k); };
const FALL = 1300; // half of gravity
// the crown: where each jet starts, how fast it goes up and to the side, how thick it is
const CROWN = [[-25, -165, 570, 8.5], [-8, -60, 690, 7], [10, 92, 715, 7.5], [29, 215, 600, 9]];
// drops thrown up where it hit: when, from where, how fast, how thick (the first four are the tips of the crown)
const THROWN = [[0, -25, -180, 595, 5.4], [0, -8, -68, 725, 4.4], [0, 10, 100, 752, 4.8], [0, 29, 232, 632, 6], [0.02, 10, 372, 575, 6.4], [0.03, 6, 560, 490, 4.4], [0.02, -6, -340, 530, 4.8]];
// and by the wave on its way
const SPRAY = [[0.17, 430, 5.6], [0.3, 390, 4.4], [0.45, 350, 5]];
const STAYS = 2.3, GONE = 2.8;

/** The splash `t` seconds after the drop hit, `left` and `right` of it to the window's edges. `line`: how thick the line is
 *  that it settles into. */
export function splashAt(t: number, left: number, right: number, line: number) {
  const far = Math.max(left, right) + 90, time = Math.max(0.42, Math.min(0.95, 0.72 * Math.sqrt(far / 1250)));
  const run = (s: number) => (far * (1 - Math.exp(-s / time * 0.72))) / (1 - Math.exp(-0.72));
  const high = (s: number) => 66 * (1 - Math.exp(-s / 0.045)) * (0.5 + 0.5 * Math.exp(-s / 0.4)) * (1 - ease(time, time + 0.5, s));
  const deep = (line + 12 * Math.exp(-t / 0.4)) * ease(0, 0.07, t) * (1 - ease(STAYS, GONE, t));
  const jets = CROWN.map(([x, vx, vy, r]) => {
    const y = vy * t - FALL * t * t;
    return { at: [x + vx * t * 0.35, -6, x + vx * t, Math.max(-6, y)], r: y > 0 && t < 0.3 ? r * ease(0, 0.03, t) * (1 - 0.72 * ease(0.15, 0.3, t)) : 0 };
  });
  const thrown = (s: number, x: number, y: number, vx: number, vy: number, r: number) => { const up = y + vy * s - FALL * s * s; return s < 0 || up < -9 ? [0, -99, 0] : [x + vx * s, up, r]; };
  const bits = [
    ...THROWN.map(([at, x, vx, vy, r]) => thrown(t - at, x, 0, vx, vy, r)),
    ...SPRAY.map(([at, vy, r]) => { const s = at * time / 0.72, v = (run(s + 0.01) - run(s)) / 0.01; return thrown(t - s, run(s), high(s) * 0.8, v * 0.62, vy, r); }),
  ];
  return { run: run(t), high: high(t), deep, ripple: 7 * Math.exp(-t / 0.5) * ease(0.05, 0.2, t), jets, bits, over: t > GONE };
}
