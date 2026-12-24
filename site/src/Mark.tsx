import { memo, useEffect, useMemo, useRef, useState, useSyncExternalStore, type RefObject } from "react";
import { Canvas, useFrame, useThree } from "@react-three/fiber";
import * as THREE from "three";
import { currentLook } from "./look";
import { BANDS } from "./bands";
import { setMetalFrame } from "./metal";
import { fineness, onFineness } from "./pace";
import { allReady, expect, ready } from "./ready";
import { compiled, watchLoss } from "./compiled";
import Rest, { type Loop } from "./Rest";
import { SPLASH, splashAt } from "./splash";
import { giveBall, wantsBall } from "./streaks";

// The logo's capsule in liquid metal, drawn the way the icon draws it: a silver base with its rim showing, and the
// lid tipped 25 degrees open on its left edge. Units: the capsule's radius is 1 and the base's centre is the origin,
// so the icon's geometry carries over exactly (its lid chord runs from (-1.03, 0.16) to (0.78, 1.01)).
//
// When the page opens, drops of mercury fall in, stretch as they fall and merge into one ball. The ball firms up into
// the capsule, crouches and pops open. After that two tails of drops wait inside it, one in the base and one in the
// lid; bring the pointer near and both pour out after it, each drop chasing the one before.
//
// The canvas covers the whole hero, behind its text. Once the pointer is on the hero a small drop runs out of the
// capsule and follows it. Over something you can click it spreads into a highlight: a pill behind the link, a bezel
// round a game icon. The hero's download button is drawn here too, as part of the same metal: at rest a thin outline
// in the lid's colour, and when the drop runs onto it the metal wells up from the drop and fills it (as metal.ts
// does for the other download buttons), swells under the pointer and ripples when pressed. The hero's text uses a difference blend, so
// letters turn dark exactly where the metal passes under them. Keyboard focus draws the same highlight.
//
// Lid, base, drops and button are one surface (a smooth minimum of their distance fields), and each drop carries its
// half's colour, so the lid's tint runs out with its drops, blends where the tails meet and sinks back into the lid.
// The drop and the button have a bright flat face, so text over them always reads. All motion is springs in JS; the
// shader only draws.

const DROPS = 10; // even ones belong to the base, odd ones to the lid
const BOX = 4.2; // the square .hero-mark box the capsule sits in, in capsule radii
const CENTRE = 0.25; // the open capsule's middle sits at the box's middle
const POUR_FROM = 4.03; // how high above the base's centre the pouring drops start
const HOME = new THREE.Vector2(0.08, -0.45); // where the base's drops wait
// where the lid's drops wait, along and across the lid's chord: high enough that the metal bending round them doesn't dent
// the rim (the owner saw it), and small there, so they don't push the lid's crown out either
const LID_HOME = new THREE.Vector2(0.05, 0.64);
const HEAD_R = 0.085; // the drop under the pointer
const REACH = 2.4; // how near the logo the pointer has to be for the tails to pour out

// The drops that pour in: where they start across, when they start falling, how big they are.
const POUR: [number, number, number][] = [
  [-0.85, 0, 0.36], [0.6, 0.07, 0.3], [-0.2, 0.13, 0.42], [1.05, 0.19, 0.26],
  [0.2, 0.26, 0.38], [-0.6, 0.32, 0.3], [0.5, 0.37, 0.34], [-1.1, 0.42, 0.22],
];
const POUR_AREA = POUR.reduce((s, [, , r]) => s + r * r, 0);

const frag = /* glsl */ `
precision highp float;
uniform vec2 uRes;
uniform vec2 uOrigin;  // the base's centre, in canvas pixels from the bottom left
uniform float uUnit;   // canvas pixels per capsule radius
uniform float uTime;
uniform vec2 uM;       // lid chord midpoint
uniform vec2 uU;       // lid chord direction
uniform float uLidB;   // lid rim ellipse, half height
uniform float uBaseB;  // base rim ellipse, half height
uniform float uStars;
uniform float uFade;
uniform vec3 uTint;
uniform vec3 uGlowCol;
uniform float uGlow;
uniform vec3 uDrops[${DROPS}]; // x, y, radius
uniform vec3 uTails[${DROPS}]; // the stretch back along the drop's path, and how much of the lid's colour it carries
uniform vec4 uHead;    // the drop under the pointer: centre, half width, half height (a circle until it takes a shape)
uniform vec3 uHeadR;   // its corner radius, and the smear back along its path
uniform vec4 uRing;    // the metal round the picked game: centre, half width, half height
uniform vec4 uRingR;   // its corner radius, where its end still is, and 0 to 1: from a ring to a drop on its way
uniform float uDrain;  // 0 to 1: it runs down and out of itself
uniform vec4 uFall;    // the drop that falls out of it after a pick: where, how thick, and how far its tail reaches up
uniform float uFallGlow; // how much that lights the background
uniform vec4 uPill;    // the hero's download button: centre, half width, half height
uniform float uPx;     // CSS pixels per capsule radius
uniform vec3 uSwell;   // the pointer over the button (CSS pixels from the base's centre, y up), and how far the metal rises
uniform vec3 uRip;     // where the last press on the button was (same pixels), and how long ago in seconds
uniform vec4 uFill;    // the metal filling the button: where it wells up (same pixels), how far it has spread, how much
                       // its front wobbles
uniform float uPool;   // radius of the ball the drops make, before it becomes the capsule
uniform float uSplit;  // 0: one ball, 1: lid and base
uniform float uSeam;   // 0 to 1: the lid's colour showing up
uniform float uOpenN;  // 0 to 1: shading moves from the closed ball to the open halves as the lid lifts
uniform float uLine;   // the seam line's half length while the capsule is shut, 0 to 1
uniform vec2 uScale;   // squash and stretch, about the capsule's bottom
uniform vec2 uShift;
uniform int uLooks;     // 5, see main(). A uniform, so the compiler keeps the loop instead of writing it out five times

const vec2 PIVOT = vec2(0.0, -1.0);

mat2 rot(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }
${BANDS}
${SPLASH}

// Inigo Quilez's star, with four points once turned 45 degrees.
float sdStar(vec2 p, float r, float m) {
  float an = 3.141593 / 4.0;
  float en = 3.141593 / m;
  vec2 acs = vec2(cos(an), sin(an));
  vec2 ecs = vec2(cos(en), sin(en));
  float bn = mod(atan(p.x, p.y), 2.0 * an) - an;
  p = length(p) * vec2(cos(bn), abs(sin(bn)));
  p -= r * acs;
  p += ecs * clamp(-dot(p, ecs), 0.0, r * acs.y / ecs.y);
  return length(p) * sign(p.x);
}

// Cheap ellipse distance, good enough for edges and bevels.
float sdEllipse(vec2 p, vec2 r) {
  r.y = max(r.y, 0.002);
  float k0 = length(p / r);
  float k1 = length(p / (r * r));
  return k0 * (k0 - 1.0) / max(k1, 1e-5);
}

float sdSeg(vec2 p, vec2 a, vec2 b) {
  vec2 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
  return length(pa - ba * h);
}

vec2 lidLocal(vec2 p) { vec2 q = p - uM; return vec2(dot(q, uU), dot(q, vec2(-uU.y, uU.x))); }
float lidOuter(vec2 p) { vec2 e = lidLocal(p); return max(length(e) - 1.0, -e.y); }
float lidRim(vec2 p) { return sdEllipse(lidLocal(p), vec2(1.0, uLidB)); }
float lid(vec2 p) { return min(lidOuter(p), lidRim(p)); }
float baseOuter(vec2 p) { return max(length(p) - 1.0, p.y); }
float baseRim(vec2 p) { return sdEllipse(p, vec2(1.0, uBaseB)); }
float base(vec2 p) { return min(baseOuter(p), baseRim(p)); }

float stars(vec2 p) {
  float k = uStars;
  if (k < 0.01) return 1.0;
  float tw = 1.0 + 0.1 * sin(uTime * 1.7);
  vec2 s1 = vec2(0.513, 0.388), s2 = vec2(0.991, 0.741) + vec2(0.02 * sin(uTime * 0.9), 0.02 * cos(uTime * 1.1));
  float a = sdStar(rot(0.785) * (p - s1), 0.27 * k * tw, 2.6);
  float b = sdStar(rot(0.785) * (p - s2), 0.105 * k, 2.6);
  return min(a, b);
}

// Page space to capsule space, with the squash.
vec2 toP(vec2 w) { return (w - uShift - PIVOT) / uScale + PIVOT; }
float sc() { return min(uScale.x, uScale.y); }

// A rounded box (a circle when its corners are as round as it is wide), swept back along where it came from so it smears
// when it moves fast: the drop under the pointer, and the metal round the picked game.
float blobD(vec2 w, vec4 b, vec3 s) {
  if (b.z < 0.005) return 9.0;
  vec2 q = w - b.xy, tl = s.yz;
  float tt = dot(tl, tl);
  if (tt > 1e-6) q -= tl * clamp(dot(q, tl) / tt, 0.0, 1.0);
  float r = min(s.x, min(b.z, b.w));
  vec2 d = abs(q) - b.zw + r;
  return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - r;
}
float headD(vec2 w) { return blobD(w, uHead, uHeadR); }
const float TUBE = 3.4; // CSS pixels
// a round belly, and a tail that thins out quickly upwards (h: 0 to 1 along it)
float fallR(float h) { return uFall.z * (0.09 + 0.91 * pow(1.0 - h, 1.75)); }
float fallD(vec2 w) {
  if (uFall.z < 0.004) return 9.0;
  vec2 q = w - uFall.xy;
  float h = clamp(q.y / max(uFall.w, 0.001), 0.0, 1.0);
  return length(vec2(q.x, q.y - h * uFall.w)) - fallR(h);
}
float ringD(vec2 w) {
  float d = blobD(w, uRing, uRingR.xyz), t = TUBE * 0.5 / uPx;
  d = mix(abs(d + t) - t, d, uRingR.w);
  if (uDrain > 0.0) d = max(d, w.y - uRing.y - uRing.w * (1.06 - 2.16 * uDrain));
  return uFall.z < 0.004 ? d : smin(d, fallD(w), 0.07); // it hangs on the ring by a neck until it lets go
}

// The download button, in CSS pixels (wp = w * uPx): its pill, the outline, and the metal filling it from the drop,
// which melts into the outline where they meet (as in metal.ts).
const float RING = 2.25;
float pillPx(vec2 wp) {
  vec2 hs = uPill.zw * uPx;
  float r = min(hs.x, hs.y);
  vec2 d = abs(wp - uPill.xy * uPx) - hs + r;
  return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - r;
}
float blobPx(vec2 wp) {
  vec2 q = wp - uFill.xy;
  return length(q) - uFill.z - uFill.w * sin(atan(q.y, q.x) * 5.0 + uTime * 9.0);
}
float pillD(vec2 w) {
  if (uPill.z < 0.005) return 9.0;
  vec2 wp = w * uPx;
  float dp = pillPx(wp);
  float ring = abs(dp + RING * 0.5) - RING * 0.5;
  if (uFill.z < 0.5) return ring / uPx;
  return smin(ring, max(blobPx(wp), dp), 3.0) / uPx;
}
// Height in CSS pixels on the button: a swell under the pointer and a ring running out from a press (as metal.ts).
float swell(vec2 wp) {
  vec2 d = wp - uSwell.xy;
  float h = uSwell.z * 7.0 * exp(-dot(d, d) / 520.0);
  float r = length(wp - uRip.xy), front = uRip.z * 240.0;
  return h + 2.2 * sin((r - front) * 0.2) * exp(-pow((r - front) / 18.0, 2.0)) * exp(-uRip.z * 2.8);
}

float dropD(int i, vec2 w) { vec3 q = uDrops[i]; return sdSeg(w, q.xy, q.xy + uTails[i].xy) - q.z; }
float tails(vec2 w) {
  float d = 9.0;
  for (int i = 0; i < ${DROPS}; i++) if (uDrops[i].z > 0.004) d = smin(d, dropD(i, w), 0.3);
  return d;
}
float body(vec2 w) { vec2 p = toP(w); return (uSplit > 0.5 ? base(p) : length(p) - uPool) * sc(); }
float lidW(vec2 w) { return uSplit > 0.5 ? lid(toP(w)) * sc() : 9.0; }
float starW(vec2 w) { return stars(toP(w)) * sc(); }
float ball(vec2 w) { return (length(toP(w)) - 1.0) * sc(); }

// How much of the lid's colour a point carries: each part pulls by how close it is, so colour runs along a neck
// instead of stopping at a line. The drop under the pointer and the button are silver, like the base.
float lidShare(vec2 w, float dB, float dL, float dF) {
  float wB = exp(-9.0 * clamp(dB, -0.25, 1.5)) + exp(-9.0 * clamp(dF, -0.25, 1.5));
  float wL = exp(-9.0 * clamp(dL, -0.25, 1.5));
  float sum = wB + wL, lidSum = wL;
  for (int i = 0; i < ${DROPS}; i++) {
    if (uDrops[i].z > 0.004) {
      float k = exp(-9.0 * clamp(dropD(i, w), -0.25, 1.5));
      sum += k;
      lidSum += k * uTails[i].z;
    }
  }
  return lidSum / sum;
}

// One metal band: dark edges, a bright crest, sharp like chrome.
float band(float x) {
  float v = 0.5 + 0.5 * cos(6.2831 * x);
  return mix(0.16, 1.0, smoothstep(0.12, 0.92, pow(v, 1.25)));
}

vec3 metal(vec2 w, vec3 nrm, float bevel) {
  float s = bandS(w, nrm) * 2.1;
  float shift = 0.012 + 0.028 * bevel;
  vec3 col = vec3(band(s + shift), band(s), band(s - shift));
  col *= 0.72 + 0.38 * nrm.z;
  col += pow(1.0 - nrm.z, 3.0) * 0.55;
  return col;
}

// bw: how far in from the edge the surface keeps rounding over. slope: extra tilt from a swell on top.
vec4 shapeNormal(float d, vec2 g, float bw, vec2 slope) {
  float depth = clamp(-d / bw, 0.0, 1.0);
  float bevel = 1.0 - smoothstep(0.0, 1.0, depth);
  return vec4(normalize(vec3(-g * bevel * 1.8 - slope * 0.5, 1.0)), bevel);
}

void main() {
  float unit = 1.0 / uUnit;
  vec2 w = (gl_FragCoord.xy - uOrigin) * unit;
  vec2 p = toP(w);

  vec2 gq = (p - vec2(0.05, 0.25)) * vec2(0.95, 0.7);
  float glow = uGlow * exp(-dot(gq, gq) * 2.4);
  vec2 fq = w - uFall.xy;
  float fallGlow = uFallGlow * exp(-dot(fq, fq) * 3.4);
  // Written as is (no blending) to a canvas whose colours aren't premultiplied, so edges, and thin parts like the
  // button's outline, keep their colour instead of darkening. The glow and the fade-in are squared to keep the look
  // they had when they were darkened that way.
  float ga = clamp(glow, 0.0, 1.0) * 0.8;
  ga *= ga;
  ga = min(1.0, ga + fallGlow * (1.0 - ga));

  // How far it is to every part, here and then a pixel to the right, left, above and below, which gives the slopes. In
  // one loop, so all of it is in the program once: written out it took Firefox more than a second to compile.
  float dH, dP, dG, dO, dR, dF, dD, dB, dL, dJ, dT, aJ, aT;
  vec2 gJ = vec2(0.0), gT = vec2(0.0), gO = vec2(0.0);
  for (int k = 0; k < uLooks; k++) {
    float side = k == 0 ? 0.0 : (k & 1) == 1 ? 1.0 : -1.0;
    vec2 axis = k < 3 ? vec2(1.0, 0.0) : vec2(0.0, 1.0), q = w + axis * (unit * side);
    float h = headD(q), l = pillD(q), o = puddleD(q), g = smin(ringD(q), o, 0.08), r = tails(q), f = smin(h, l, 0.06), d = smin(f, r, 0.3);
    // The drop under the pointer melts into the button's outline over a short neck, the tails into everything; lid and
    // base touch without melting together, and the drops melt into either. The ring keeps to itself.
    // Most of the hero is empty: leave early unless near the capsule (and its glow) or a drop.
    if (k == 0 && min(d, g) > 0.12 + unit && fallGlow < 0.004 && length(p - vec2(0.05, 0.25)) > 2.6) { gl_FragColor = vec4(0.0); return; }
    float b = body(q), i = lidW(q), j = min(smin(min(b, i), d, 0.34), g), t = starW(q);
    if (k == 0) {
      dH = h; dP = l; dG = g; dO = o; dR = r; dF = f; dD = d; dB = b; dL = i; dJ = j; dT = t;
      aJ = smoothstep(unit, -unit, dJ);
      aT = smoothstep(unit, -unit, dT);
      // no metal here, only its glow: that needs no slopes
      if (aJ + aT <= 0.0) { gl_FragColor = vec4(uGlowCol * ga / max(ga, 1e-4), ga * uFade * uFade); return; }
    } else { gJ += axis * (j * side); gT += axis * (t * side); gO += axis * (ball(q) * side); }
  }

  // Where the drop under the pointer or the button is the nearest part, it shades like the download button: a thin
  // rounded edge on the drop; on the button a thin tube for the outline, and where it has filled, the button's own
  // deeper edge and a swell under the pointer.
  float faceShare = smoothstep(-0.06, 0.06, min(min(dB, dL), dR) - min(min(dH, dP), dG));
  float onRing = step(dG, min(dH, dP)) * faceShare;
  float onPill = smoothstep(-0.02, 0.02, dH - dP) * faceShare * (1.0 - onRing);
  vec2 slope = vec2(0.0);
  vec2 wp = w * uPx;
  float filled = uFill.z < 0.5 ? 0.0 : smoothstep(2.0, -2.0, blobPx(wp));
  if (onPill * filled > 0.0) {
    vec2 ex = vec2(0.5, 0.0);
    slope = vec2(swell(wp + ex.xy) - swell(wp - ex.xy), swell(wp + ex.yx) - swell(wp - ex.yx)) * onPill * filled;
  }
  // The splash is as round as it's thick there; its line is as thin as the ring.
  float onPool = dO > 4.0 ? 0.0 : onRing * smoothstep(0.05, 0.0, dO - dG), thrown = 0.0, high = 0.0;
  vec2 at = (w - uSplash.xy) * uWet.y;
  if (onPool > 0.0) { high = puddle(at.x); thrown = smoothstep(-6.0, 9.0, at.y - high); high = mix(high, 9.0, thrown); }
  float bw = mix(0.32, mix(mix(0.07, mix(mix(TUBE * 0.5 / uPx, 0.085, max(uRingR.w, smoothstep(0.05, 0.0, fallD(w) - dG))), clamp(high * 0.6, 1.7, 24.0) / uWet.y, onPool), onRing), mix(RING * 0.5 / uPx, uPill.w * 0.8, filled), onPill), faceShare);
  vec4 nJ = shapeNormal(dJ, gJ / (2.0 * unit), bw, slope);
  // While the capsule is shut, the halves shade as the one ball they came from; the seam is a drawn line.
  if (uSplit > 0.5 && uOpenN < 1.0) {
    float dO = ball(w);
    vec4 nO = shapeNormal(dO, gO / (2.0 * unit), 0.32, vec2(0.0));
    nJ = vec4(normalize(mix(nO.xyz, nJ.xyz, uOpenN)), mix(nO.w, nJ.w, uOpenN));
  }

  vec3 tinted = mix(vec3(1.0), uTint * 1.35, 0.62);
  vec3 silverCol = mix(vec3(1.0), vec3(0.93, 0.95, 1.0) + uTint * 0.06, 0.8);
  float share = uSplit > 0.5 ? lidShare(w, dB, dL, dF) * uSeam : 0.0;
  vec3 col = metal(w, nJ.xyz, nJ.w) * mix(silverCol, tinted, share);
  if (faceShare > 0.0) col = mix(col, face(w, nJ.xyz, nJ.w, mix(mix(0.14, 0.42, onRing * (1.0 - uRingR.w)), mix(0.42, 0.14, filled), onPill)), faceShare);
  // the button's outline wears the lid's colour; the metal that fills it is silver, like the base
  if (onPill > 0.0) col *= mix(vec3(1.0), tinted, onPill * smoothstep(-RING - 2.5, -RING + 0.5, pillPx(wp)));
  // and so does the ring
  col *= mix(vec3(1.0), tinted, onRing);
  // So does the splash. Long low waves run through it and bend what it reflects; what it throws up is as smooth as a drop.
  if (onPool > 0.0) {
    vec2 g = gJ / (2.0 * unit), waves = (1.0 - nJ.w) * (1.0 - thrown) * smoothstep(5.0, 16.0, high) * vec2(0.55 * cos(at.x / 47.0 + at.y / 40.0 - uTime * 3.0), 0.6 * cos(at.y / 13.0 + 1.6 * sin(at.x / 70.0 + uTime)));
    vec3 pool = face(w, normalize(vec3(-g * nJ.w * 1.8 - waves, 1.0)), nJ.w, mix(0.42, 0.08, smoothstep(4.0, 16.0, high))) * tinted;
    pool *= 1.0 - 0.5 * smoothstep(0.25, 1.0, 1.0 - at.y / max(high, 1.0)) * smoothstep(6.0, 20.0, high) * (1.0 - thrown); // the deeper, the darker
    col = mix(col, mix(pool, drip(normalize(vec3(g * nJ.w * 1.8, 1.0)), tinted, 1.0), max(thrown, 0.3 * smoothstep(5.0, 16.0, high))), onPool);
  }
  // The drop that falls out of it is liquid: round and smooth, dark below, with one highlight. The bands of the big metal
  // would cut something this small into facets.
  float onFall = uFall.z < 0.004 ? 0.0 : onRing * smoothstep(0.035, 0.0, fallD(w) - dG) * (1.0 - onPool);
  if (onFall > 0.0) {
    vec2 fv = w - uFall.xy;
    float up = clamp(fv.y / max(uFall.w, 0.001), 0.0, 1.0);
    vec2 across = vec2(fv.x, fv.y - up * uFall.w) / fallR(up);
    col = mix(col, drip(vec3(across, sqrt(max(0.0, 1.0 - dot(across, across)))), tinted, 1.0 - up), onFall);
  }

  // The insides of the open halves; a drop crossing an opening stays metal.
  float clear = smoothstep(-unit, unit, dD);
  // (the openings only show once they have some height, so a shut capsule has no hairline)
  float inLid = uSplit > 0.5 ? smoothstep(unit, -unit, lidRim(p)) * clear * smoothstep(0.0, 0.05, uLidB) : 0.0;
  float inBase = uSplit > 0.5 ? smoothstep(unit, -unit, baseRim(p)) * clear * smoothstep(0.0, 0.03, uBaseB) : 0.0;
  vec3 flat3 = vec3(0.0, 0.0, 1.0);
  float lidSide = clamp(lidLocal(p).y / max(uLidB, 0.01) * 0.5 + 0.5, 0.0, 1.0);
  vec3 lidIn = metal(w, flat3, 0.0) * uTint * mix(0.62, 0.34, lidSide) + uGlowCol * glow * 0.5;
  float baseSide = clamp(p.y / max(uBaseB, 0.01) * 0.5 + 0.5, 0.0, 1.0);
  vec3 baseIn = metal(w, flat3, 0.0) * vec3(0.7, 0.72, 0.8) * mix(0.32, 0.86, baseSide) + uGlowCol * glow * 0.7;
  col = mix(col, baseIn, inBase);
  col = mix(col, lidIn, inLid);
  // The seam: a dark line across the shut capsule that draws in from the middle and, as the lid pops, shrinks back
  // into it.
  if (uLine > 0.001) {
    float u = unit / sc();
    float seam = smoothstep(0.016 + u, 0.016 - u, abs(p.y)) * smoothstep(uLine + u, uLine - u, abs(p.x));
    col *= 1.0 - 0.72 * seam;
  }

  float a = aJ;
  if (aT > 0.0) {
    vec4 nT = shapeNormal(dT, gT / (2.0 * unit), 0.32, vec2(0.0));
    col = mix(col, metal(w, nT.xyz, nT.w) * 0.6 + 0.5, aT);
    a = aT + a * (1.0 - aT);
  }
  col += uGlowCol * glow * 0.18;

  vec3 outC = col * a + uGlowCol * ga * (1.0 - a);
  float outA = a + ga * (1.0 - a);
  gl_FragColor = vec4(outC / max(outA, 1e-4), outA * uFade * uFade);
}
`;

const vert = /* glsl */ `void main() { gl_Position = vec4(position.xy, 0.0, 1.0); }`;

// Shader colours stay in sRGB: THREE.Color would convert them to linear and darken the tint.
const hexVec = (hex: string) => {
  const n = parseInt(hex.replace("#", ""), 16);
  return new THREE.Vector3(((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255);
};

const HANG_GLOW = 0.24; // seconds into the fall when its glow comes on
const OPEN_ANGLE = (25 * Math.PI) / 180;
const HINGE_OPEN = new THREE.Vector2(-1.0346, 0.1646);

// The pointer, in the window's pixels. `inside`: it's over the hero (a mouse, or a finger that's down). `target`: the
// thing under it that the metal takes the shape of. `focus`: the same for keyboard focus.
interface Pointer {
  cx: number; cy: number; seen: boolean; live: boolean; inside: boolean; scroll: number;
  target: Element | null; focus: Element | null; press: number;
  rip: { dx: number; dy: number; at: number }; // a press on the download button, from its middle
  pick: (el: Element | null) => void;
}

// The shape the metal takes over a thing, in the window's pixels: left, top, width, height, corner radius. `by`: how far it
// stands out round a game's icon.
function fit(el: Element, by = 3): [number, number, number, number, number] {
  const kind = el.getAttribute("data-metal");
  const b = (kind === "icon" ? el.firstElementChild ?? el : el).getBoundingClientRect();
  if (kind === "icon") return [b.left - by, b.top - by, b.width + 2 * by, b.height + 2 * by, b.width * 0.24 + by];
  return [b.left - 8, b.top - 2, b.width + 16, b.height + 4, (b.height + 4) / 2];
}

type DropState = "wait" | "fall" | "merge" | "home";
interface Drop { p: THREE.Vector2; v: THREE.Vector2; r: number; state: DropState; m: number }

interface Motion {
  phase: "pour" | "form" | "crouch" | "idle";
  time: number; phaseAt: number; lastMerge: number;
  pool: number; poolV: number; area: number;
  sy: number; syV: number; shift: number; shiftV: number;
  split: number; seam: number; line: number; openAt: number;
  open: number; openV: number;
  glow: number; hover: number; fade: number;
  // the drop under the pointer: centre, half sizes and corner radius, each on a spring
  hx: number; hy: number; hvx: number; hvy: number;
  hw: number; hwV: number; hh: number; hhV: number; hr: number; hrV: number;
  pressSeen: number;
  shape: Element | null; // the icon the drop is round
  // the metal round the picked game: its front and its end (each on a spring), its size (0 to 1), how loose it is (0: a ring,
  // 1: a drop on its way), how far it has drained and which game it's for, and where
  // the drop that falls out of it: which game it's for, how long ago it began (seconds), how fast it falls, and where
  fall: { on: Element | null; t: number; x: number; y: number; v: number; hit: boolean };
  // the splash: how long ago the drop hit (seconds), where, how deep the metal stands, how far out, and how much of its waves is left
  puddle: { t: number; x: number; y: number; deep: number; wet: number; waves: number };
  ring: { x: number; y: number; vx: number; vy: number; ex: number; ey: number; evx: number; evy: number; size: number; sizeV: number; loose: number; drain: number; on: Element | null; cx: number; cy: number };
  // the button: how far the metal rises under the pointer, and where (CSS pixels from the base's centre)
  lift: number; sx: number; sy2: number; drawn: boolean; warm: boolean;
  // the metal filling the button: where it wells up (CSS pixels from the button's middle, y up) and how far it reaches
  fcx: number; fcy: number; fill: number; fillV: number;
}

const spring = (x: number, v: number, to: number, k: number, damp: number, dt: number): [number, number] => {
  const nv = v + ((to - x) * k - v * damp) * dt;
  return [x + nv * dt, nv];
};
// the same, by damping ratio (under 1 overshoots), in two steps so stiff springs stay steady at 30 fps
const springZ = (x: number, v: number, to: number, k: number, zeta: number, dt: number): [number, number] => {
  const damp = 2 * zeta * Math.sqrt(k);
  [x, v] = spring(x, v, to, k, damp, dt / 2);
  return spring(x, v, to, k, damp, dt / 2);
};

function MarkMesh({ intro, ptr, box, anchor, onOpen }: {
  intro: boolean; ptr: Pointer; box: RefObject<HTMLDivElement | null>; anchor: RefObject<HTMLElement | null>; onOpen?: () => void;
}) {
  const { size, viewport } = useThree();
  const lid = useRef({ hex: "", tint: new THREE.Vector3() }); // the look's lid colour, which the ball blends over to
  const m = useRef<Motion>({
    ...(intro
      ? { phase: "pour", pool: -0.05, area: 0, split: 0, seam: 0, open: 0, glow: 0, fade: 1 }
      : { phase: "idle", pool: 1, area: POUR_AREA, split: 1, seam: 1, open: 1, glow: 0.18, fade: 0 }),
    time: 0, phaseAt: 0, lastMerge: 0, poolV: 0, sy: 1, syV: 0, shift: 0, shiftV: 0, line: 0, openAt: -1, openV: 0, hover: 0,
    hx: HOME.x, hy: HOME.y, hvx: 0, hvy: 0, hw: 0, hwV: 0, hh: 0, hhV: 0, hr: 0, hrV: 0, pressSeen: 0, shape: null,
    fall: { on: null, t: -1, x: 0, y: 0, v: 0, hit: false },
    puddle: { t: -1, x: 0, y: 0, deep: 0, wet: 0, waves: 1 },
    ring: { x: 0, y: 0, vx: 0, vy: 0, ex: 0, ey: 0, evx: 0, evy: 0, size: 0, sizeV: 0, loose: 0, drain: 0, on: null, cx: 0, cy: 0 },
    lift: 0, sx: 0, sy2: 0, drawn: false, warm: false, fcx: 0, fcy: 0, fill: 0, fillV: 0,
  } as Motion);
  // how fast the page scrolls (px/s, smoothed): the idle capsule lags behind it and stretches like a drop in moving water
  const scroll = useRef({ y: typeof scrollY === "number" ? scrollY : 0, v: 0, at: 0 });
  const drops = useMemo<Drop[]>(() => Array.from({ length: DROPS }, (_, i) => {
    const pour = intro ? POUR[i] : undefined;
    return pour
      ? { p: new THREE.Vector2(pour[0], POUR_FROM + pour[2] + 0.3), v: new THREE.Vector2(0, -4), r: pour[2], state: "wait", m: 0 }
      : { p: HOME.clone(), v: new THREE.Vector2(), r: 0.2, state: "home", m: 0 };
  }), []); // eslint-disable-line react-hooks/exhaustive-deps
  const uniforms = useMemo(() => ({
    uRes: { value: new THREE.Vector2() },
    uOrigin: { value: new THREE.Vector2() },
    uUnit: { value: 100 },
    uTime: { value: 0 },
    uM: { value: new THREE.Vector2() },
    uU: { value: new THREE.Vector2(1, 0) },
    uLidB: { value: 0 },
    uBaseB: { value: 0 },
    uStars: { value: 0 },
    uFade: { value: 0 },
    uTint: { value: hexVec(currentLook().lid) },
    uGlowCol: { value: hexVec(currentLook().lid) },
    uGlow: { value: 0 },
    uDrops: { value: Array.from({ length: DROPS }, () => new THREE.Vector3()) },
    uTails: { value: Array.from({ length: DROPS }, () => new THREE.Vector3()) },
    uHead: { value: new THREE.Vector4() },
    uHeadR: { value: new THREE.Vector3() },
    uRing: { value: new THREE.Vector4() },
    uRingR: { value: new THREE.Vector4() },
    uDrain: { value: 0 },
    uFall: { value: new THREE.Vector4() },
    uFallGlow: { value: 0 },
    uSplash: { value: new THREE.Vector4() },
    uPuddle: { value: new THREE.Vector4() },
    uWet: { value: new THREE.Vector2(0, 1) }, // (never 0: the ball divides by it, and no number is what gave it seams until the first splash)
    uJets: { value: Array.from({ length: 4 }, () => new THREE.Vector4()) },
    uJetR: { value: [0, 0, 0, 0] },
    uBits: { value: Array.from({ length: 10 }, () => new THREE.Vector3()) },
    uPill: { value: new THREE.Vector4() },
    uPx: { value: 100 },
    uSwell: { value: new THREE.Vector3() },
    uRip: { value: new THREE.Vector3(0, 0, 99) },
    uFill: { value: new THREE.Vector4() },
    uPool: { value: -0.05 },
    uSplit: { value: 0 },
    uSeam: { value: 0 },
    uOpenN: { value: 0 },
    uLine: { value: 0 },
    uScale: { value: new THREE.Vector2(1, 1) },
    uShift: { value: new THREE.Vector2() },
    uLooks: { value: 5 },
  }), []); // eslint-disable-line react-hooks/exhaustive-deps

  useFrame(({ gl, scene, camera }, rawDt) => {
    const dt = Math.min(rawDt, 1 / 30);
    const s = m.current;
    const u = uniforms;
    const area = box.current, mark = anchor.current, hero = area?.parentElement;
    if (!area || !mark || !hero) return;
    // from the first frame this draws the hero's download button too (the CSS hands it over)
    if (!s.drawn) { s.drawn = true; hero.classList.add("poured"); }
    // it pours once everything the opening shows can be drawn without a stop (ready.ts)
    if (s.phase !== "pour" || s.time > 0 || allReady()) {
      if (s.phase === "pour" && !s.time) performance.mark("pour"); // for the scripts that time the opening
      s.time += dt;
    }
    const t = s.time;

    // Where the capsule sits on the canvas: its box (.hero-mark) is BOX radii across, and the base's centre sits
    // CENTRE below the box's middle.
    const cr = area.getBoundingClientRect(), ar = mark.getBoundingClientRect();
    const px = ar.height / BOX || 100;
    const ox = ar.left - cr.left + ar.width / 2, oy = ar.top - cr.top + ar.height / 2 + CENTRE * px;
    const dpr = viewport.dpr;
    u.uRes.value.set(size.width * dpr, size.height * dpr);
    u.uOrigin.value.set(ox * dpr, (cr.height - oy) * dpr);
    u.uUnit.value = px * dpr;
    u.uPx.value = px;
    setMetalFrame(ar.left + scrollX + ar.width / 2, ar.top + scrollY + ar.height / 2 + CENTRE * px, px);
    // window pixels to capsule units
    const toU = (x: number, y: number) => new THREE.Vector2((x - cr.left - ox) / px, -(y - cr.top - oy) / px);

    u.uTime.value = t;
    s.fade = Math.min(1, s.fade + dt / 0.3);
    const sc = scroll.current, now = performance.now();
    // back from a rest (Rest.tsx): how far the page went meanwhile isn't its speed
    if (now - sc.at > 250) { sc.y = scrollY; sc.v = 0; }
    sc.at = now;
    if (dt > 0) {
      const v = sc.v + ((scrollY - sc.y) / dt - sc.v) * Math.min(1, dt * 8);
      sc.v = Number.isFinite(v) ? Math.max(-6000, Math.min(6000, v)) : 0;
    }
    sc.y = scrollY;
    // the page moved under a still pointer: see what's under it now
    if (ptr.seen && ptr.scroll !== scrollY) { ptr.scroll = scrollY; ptr.pick(document.elementFromPoint(ptr.cx, ptr.cy)); }

    // The pour: each drop falls, curving in towards the middle, and merges into the ball when it reaches it.
    const centre = new THREE.Vector2(0, s.shift);
    if (s.phase === "pour") {
      drops.forEach((d, i) => {
        if (d.state === "wait" && t > POUR[i][1]) d.state = "fall";
        if (d.state === "fall") {
          d.v.y -= 30 * dt;
          d.v.x += (-d.p.x * 14 - d.v.x * 3) * dt;
          d.p.addScaledVector(d.v, dt);
          if (d.p.distanceTo(centre) < Math.max(s.pool, 0.15) + d.r * 0.4 || d.p.y < centre.y - 0.3) {
            d.state = "merge";
            s.area += d.r * d.r;
            const hit = d.r / 0.36;
            s.syV -= 4.2 * hit;
            s.shiftV -= 1.6 * hit;
            s.lastMerge = t;
          }
        } else if (d.state === "merge") {
          d.m = Math.min(1, d.m + dt / 0.14);
          d.p.lerp(centre, Math.min(1, dt * 14));
          d.v.multiplyScalar(0.8);
          if (d.m >= 1) { d.state = "home"; d.v.set(0, 0); }
        }
      });
      if (drops.every((d) => d.state === "home") && t > s.lastMerge + 0.22) { s.phase = "form"; s.phaseAt = t; }
    }

    // The ball firms up into the capsule, crouches, and pops open.
    if (s.phase === "pour") {
      [s.pool, s.poolV] = spring(s.pool, s.poolV, Math.sqrt(s.area / POUR_AREA), 140, 11, dt);
      [s.sy, s.syV] = spring(s.sy, s.syV, 1, 170, 9, dt);
    } else if (s.phase === "form") {
      s.pool += (1 - s.pool) * Math.min(1, dt * 18);
      s.sy += (1 - s.sy) * Math.min(1, dt * 18);
      if (t - s.phaseAt > 0.12) { s.pool = 1; s.poolV = 0; s.sy = 1; s.syV = 0; s.split = 1; s.phase = "crouch"; s.phaseAt = t; }
    } else if (s.phase === "crouch") {
      [s.sy, s.syV] = spring(s.sy, s.syV, 0.86, 260, 20, dt);
      if (t - s.phaseAt > 0.2) { s.phase = "idle"; s.phaseAt = t; s.openAt = t; s.syV += 6; s.openV = 9; s.glow = 1.6; onOpen?.(); }
    } else {
      [s.sy, s.syV] = spring(s.sy, s.syV, 1 + Math.min(0.09, Math.abs(sc.v) * 0.00004), 170, 9, dt);
    }
    if (s.split) s.seam = Math.min(1, s.seam + dt / 0.35);
    // the seam line draws in while the capsule crouches, then shrinks away over the pop
    if (s.phase === "crouch") s.line += (1 - s.line) * Math.min(1, dt * 22);
    else if (s.openAt >= 0) {
      const k = Math.min(1, (t - s.openAt) / 0.38);
      s.line = Math.min(s.line, 1 - k * k * (3 - 2 * k));
    }
    const idle = s.phase === "idle";
    // scrolling down carries the page up, so the capsule trails a little below its place and springs back when you stop
    const trail = Math.max(-0.12, Math.min(0.12, -sc.v * 0.00006));
    [s.shift, s.shiftV] = spring(s.shift, s.shiftV, idle ? Math.sin(t * 1.3) * 0.03 + trail : 0, 120, 10, dt);

    // the pointer in capsule units, kept on the canvas
    const pu = toU(ptr.cx, ptr.cy);
    pu.x = Math.max(-ox / px + HEAD_R, Math.min((cr.width - ox) / px - HEAD_R, pu.x));
    pu.y = Math.max(-(cr.height - oy) / px + HEAD_R, Math.min(oy / px - HEAD_R, pu.y));
    const fromLogo = Math.hypot(pu.x, pu.y - CENTRE);
    const over = ptr.inside && fromLogo < 1.35;
    s.hover += ((over && idle ? 1 : 0) - s.hover) * Math.min(1, dt * 6);
    [s.open, s.openV] = spring(s.open, s.openV, idle ? 1 + 0.12 * s.hover : 0, 70, 9, dt);
    const rest = idle ? 0.18 + 0.06 * s.hover : 0;
    s.glow += (rest - s.glow) * Math.min(1, dt * (idle ? 1.6 : 10));

    // The lid's pose, in capsule space.
    const o = Math.max(0, s.open);
    const ang = OPEN_ANGLE * o;
    const ux = Math.cos(ang), uy = Math.sin(ang);
    const hx = -1 + (HINGE_OPEN.x + 1) * o, hy = HINGE_OPEN.y * o;
    const mx = hx + ux, my = hy + uy;

    // Where each tail waits, in page space: inside the base, and inside the lid (which moves as it opens).
    const sx = 1 / Math.sqrt(Math.max(s.sy, 0.2));
    const toPage = (qx: number, qy: number) => new THREE.Vector2(qx * sx, (qy + 1) * s.sy - 1 + s.shift);
    const baseHome = toPage(HOME.x, HOME.y);
    const lidHome = toPage(mx + ux * LID_HOME.x - uy * LID_HOME.y, my + uy * LID_HOME.x + ux * LID_HOME.y);

    // The drop under the pointer. Over something it can take the shape of, it spreads into that shape; elsewhere on
    // the hero (the download button too, which fills from it) it's a small round drop on the pointer; with the
    // pointer gone it goes back into the base and hides there.
    // On the picked game it's gone: the ring is there already, and a drop hiding behind the icon would crawl out again.
    // Round the other icons it wells up on the spot, and drains there before it's anywhere else.
    const chosen = hero.querySelector('.pick[aria-pressed="true"]');
    const lead = idle ? (ptr.inside ? ptr.target : ptr.focus) : null;
    const hides = !!lead && lead === chosen;
    let shaped = !!lead && lead.isConnected && lead.getAttribute("data-metal") !== "button" && !hides;
    const icon = shaped && lead!.getAttribute("data-metal") === "icon" ? lead : null;
    const drains = !!s.shape && s.shape !== icon && s.shape.isConnected && s.hw > 0.02;
    if (!drains && s.shape !== icon) {
      s.shape = icon;
      const [l, tp, w, h] = icon ? fit(icon) : [ptr.cx, ptr.cy, 0, 0], at = icon || ptr.inside ? toU(l + w / 2, tp + h / 2) : baseHome;
      s.hx = at.x; s.hy = at.y; s.hw = s.hh = s.hr = 0.01;
      s.hvx = s.hvy = s.hwV = s.hhV = s.hrV = 0;
    }
    // the tails only pour out while the pointer is near the logo
    const pour = idle && ptr.inside && fromLogo < REACH;
    let tx = baseHome.x, ty = baseHome.y, tw = 0.08, th = 0.08, tr = 0.08;
    if (drains) {
      const [l, tp, w, h] = fit(s.shape!), c = toU(l + w / 2, tp + h / 2);
      tx = c.x; ty = c.y; tw = th = tr = 0; shaped = true;
    } else if (hides) { tx = pu.x; ty = pu.y; tw = th = tr = 0; }
    else if (shaped) {
      const [l, tp, w, h, r] = fit(lead!);
      const c = toU(l + w / 2, tp + h / 2);
      tx = c.x; ty = c.y; tw = w / 2 / px; th = h / 2 / px; tr = r / px;
    } else if (idle && ptr.inside) { tx = pu.x; ty = pu.y; tw = th = tr = HEAD_R; }
    if (!idle) { s.hx = baseHome.x; s.hy = baseHome.y; s.hw = s.hh = s.hr = 0; s.hvx = s.hvy = s.hwV = s.hhV = s.hrV = 0; }
    else {
      [s.hx, s.hvx] = springZ(s.hx, s.hvx, tx, shaped ? 210 : 320, shaped ? 0.55 : 0.62, dt);
      [s.hy, s.hvy] = springZ(s.hy, s.hvy, ty, shaped ? 210 : 320, shaped ? 0.55 : 0.62, dt);
      // a press squashes it, and it wobbles back
      if (ptr.press > s.pressSeen) { s.pressSeen = ptr.press; s.hwV += 2 * s.hw; s.hhV -= 2 * s.hh; }
      const gone = drains || hides, k = gone ? 700 : 230, zeta = gone ? 0.9 : 0.42;
      [s.hw, s.hwV] = springZ(s.hw, s.hwV, tw, k, zeta, dt);
      [s.hh, s.hhV] = springZ(s.hh, s.hhV, th, k, zeta, dt);
      [s.hr, s.hrV] = springZ(s.hr, s.hrV, tr, k, gone ? 0.9 : 0.5, dt);
    }

    // The ring round the picked game. It wells up there, and drains there when nothing is picked. To another game it lets go:
    // the tube closes up into a drop that slides under the row, its front ahead of its end, and snaps round the new icon.
    const g = s.ring;
    if (chosen && idle) {
      const [l, tp, w, h, r] = fit(chosen, 5.5), c = toU(l + w / 2, tp + h / 2), half = w / 2 / px;
      if (g.drain > 0.5) g.size = g.sizeV = 0;
      g.drain = 0;
      if (g.size < 0.02 || !g.on?.isConnected) { g.x = g.ex = c.x; g.y = g.ey = c.y; g.vx = g.vy = g.evx = g.evy = 0; g.loose = 0; }
      // the icon moves too (it hops under the pointer, and floats with the page), and its ring sits tight on it
      if (g.on === chosen) { g.x += c.x - g.cx; g.ex += c.x - g.cx; g.y += c.y - g.cy; g.ey += c.y - g.cy; }
      g.on = chosen; g.cx = c.x; g.cy = c.y;
      // on its way it goes below the icons, where it can be seen
      const under = (x: number) => c.y - half * 1.5 * THREE.MathUtils.smoothstep(Math.abs(x - c.x) / half, 0.35, 1.7);
      [g.x, g.vx] = springZ(g.x, g.vx, c.x, 560, 0.86, dt);
      [g.y, g.vy] = springZ(g.y, g.vy, under(g.x), 760, 0.8, dt);
      [g.ex, g.evx] = springZ(g.ex, g.evx, c.x, 330, 0.95, dt);
      [g.ey, g.evy] = springZ(g.ey, g.evy, under(g.ex), 600, 0.85, dt);
      // it opens as soon as its front is there, while its end still follows
      const off = (Math.hypot(g.x - c.x, g.y - c.y) + 0.45 * Math.hypot(g.ex - c.x, g.ey - c.y)) / half;
      g.loose += (THREE.MathUtils.smoothstep(off, 0.75, 1.7) - g.loose) * Math.min(1, dt * 40);
      [g.size, g.sizeV] = springZ(g.size, g.sizeV, 1 - 0.58 * g.loose, 640, 0.48, dt);
      const long = Math.hypot(g.ex - g.x, g.ey - g.y), size = Math.max(0, g.size) * (1 - 0.35 * Math.min(1, long / 1.4)), hw = half * size, hh = (h / 2 / px) * size;
      u.uRing.value.set(g.x, g.y, hw, hh);
      u.uRingR.value.set(THREE.MathUtils.lerp((r / px) * size, hw, g.loose), g.ex - g.x, g.ey - g.y, g.loose);
      u.uDrain.value = 0;
    } else if (g.size > 0) {
      g.drain += dt / 0.3;
      if (g.drain >= 1 || !g.on?.isConnected) { g.size = g.sizeV = g.drain = 0; g.on = null; u.uRing.value.set(0, 0, 0, 0); }
      else {
        const [l, tp, w, h, r] = fit(g.on, 5.5), c = toU(l + w / 2, tp + h / 2);
        u.uRing.value.set(c.x, c.y, w / 2 / px, h / 2 / px);
        u.uRingR.value.set(r / px, 0, 0, 0);
        u.uDrain.value = g.drain * g.drain * (3 - 2 * g.drain);
      }
    }
    // fast, it smears back along its path, and a round drop thins to keep its size
    const smear = new THREE.Vector2(-s.hvx, -s.hvy).multiplyScalar(shaped ? 0.012 : 0.02);
    if (smear.length() > 0.45) smear.setLength(0.45);
    const thin = shaped ? 1 : 1 - 0.3 * Math.min(1, smear.length() / 0.45);
    u.uHead.value.set(s.hx, s.hy, Math.max(0, s.hw) * thin, Math.max(0, s.hh) * thin);
    u.uHeadR.value.set(Math.max(0, s.hr) * thin, smear.x, smear.y);

    // As the ring closes round a new pick, one drop runs out of it: it swells and sags, hangs for a moment, lets go and falls
    // to the bottom of the window, where it splashes; from there it goes on to the screens below (flow.ts). A new pick starts it over.
    const f = s.fall, bottom = Math.min(cr.height, innerHeight - cr.top), floor = -(bottom - oy) / px;
    if (f.on !== chosen) { f.t = chosen && idle && f.on !== undefined && s.time > 3 ? 0 : -1; f.on = chosen; f.hit = false; }
    if (f.t >= 0) {
      f.t += dt;
      const HANG = 0.2, GO = 0.46, full = 8.5 / px, lip = g.y - (g.size * (chosen ? chosen.getBoundingClientRect().height / 2 + 5.5 : 0)) / px;
      let thick = 0, tail = 0;
      if (f.t < GO) {
        const k = THREE.MathUtils.clamp((f.t - HANG) / (GO - HANG), 0, 1);
        thick = full * (1 - (1 - k) ** 3);
        f.x = g.x; f.y = lip - (3 + 13 * k * k) / px; f.v = 0.5;
        tail = Math.max(0, lip - f.y);
      } else {
        f.v += (2900 / px) * dt;
        f.y -= f.v * dt;
        thick = full * (1 - 0.22 * Math.min(1, f.v * 0.09));
        tail = Math.min(0.62, 0.1 + f.v * 0.05);
        if (!f.hit && f.y < floor) { f.hit = true; const q = s.puddle; if (q.t < 0) q.wet = q.deep = 0; q.t = 0; q.waves = 1; q.x = f.x; q.y = bottom; }
        if (f.y + tail < floor - 0.1) { f.t = -1; thick = 0; }
      }
      u.uFall.value.set(f.x, f.y, thick, tail);
    } else u.uFall.value.z = 0;
    const lit = f.t >= HANG_GLOW ? 0.34 : 0;
    u.uFallGlow.value += (lit - u.uFallGlow.value) * Math.min(1, dt * (lit ? 9 : 7));
    if (u.uFallGlow.value < 0.004 && !lit) u.uFallGlow.value = 0;
    const q = s.puddle;
    if (q.t >= 0) {
      q.t += dt;
      // the next drop is on its way: the waves calm down, so it falls into a still line
      if (f.t >= 0 && !f.hit) q.waves = Math.max(0, q.waves - dt / 0.3);
      const k = THREE.MathUtils.clamp(innerHeight / 632, 0.8, 2.4), left = (ox + q.x * px) / k, splash = splashAt(q.t, left, cr.width / k - left, 3.4 / k);
      q.deep += (splash.deep - q.deep) * Math.min(1, dt * 22);
      q.wet = Math.max(q.wet, splash.run);
      u.uSplash.value.set(q.x, -(q.y - oy) / px, splash.run, splash.high * q.waves);
      u.uPuddle.value.set(q.deep, splash.ripple * q.waves, left, cr.width / k - left);
      u.uWet.value.set(q.wet, px / k);
      splash.jets.forEach((j, i) => { u.uJets.value[i].fromArray(j.at); u.uJetR.value[i] = j.r; });
      splash.bits.forEach((b, i) => u.uBits.value[i].fromArray(b));
      if (splash.over && q.deep < 0.05) { q.t = -1; u.uWet.value.x = 0; }
    }

    // The hero's download button, where it is now (it floats and pops in like the rest of the text). It grows out of
    // nothing as it fades in. With the pointer on it, metal wells up from the drop and spreads until it fills the
    // outline; Tab to it and it fills from the middle; leave and it drains back out where the pointer left. The
    // filled metal rises under the pointer and ripples from a press, as on the other buttons.
    const btn = hero.querySelector<HTMLElement>('.mbtn[data-metal="button"]');
    if (btn) {
      const b = btn.getBoundingClientRect();
      const grow = THREE.MathUtils.smoothstep(parseFloat(getComputedStyle(btn.parentElement ?? btn).opacity) || 0, 0.1, 1);
      const c = toU(b.left + b.width / 2, b.top + b.height / 2);
      u.uPill.value.set(c.x, c.y, (b.width / 2 / px) * grow, (b.height / 2 / px) * grow);
      const onBtn = ptr.inside && ptr.target === btn;
      const fillOn = idle && (onBtn || (!ptr.inside && ptr.focus === btn));
      const bw2 = b.width / 2, bh2 = b.height / 2;
      if (onBtn) {
        // from right under the pointer (the drop runs in after it), kept on the button
        const dx = ptr.cx - (b.left + bw2), dy = -(ptr.cy - (b.top + bh2));
        const fx = Math.max(-bw2, Math.min(bw2, dx)), fy = Math.max(-bh2, Math.min(bh2, dy));
        if (s.fill < 0.5) { s.fcx = fx; s.fcy = fy; }
        s.fcx += (fx - s.fcx) * Math.min(1, dt * 9);
        s.fcy += (fy - s.fcy) * Math.min(1, dt * 9);
      } else if (fillOn && s.fill < 0.5) { s.fcx = 0; s.fcy = 0; }
      const cover = fillOn ? Math.hypot(bw2 + Math.abs(s.fcx), bh2 + Math.abs(s.fcy)) + 4 : 0;
      [s.fill, s.fillV] = springZ(s.fill, s.fillV, cover, 190, 0.8, dt);
      if (s.fill < 0) { s.fill = 0; s.fillV = 0; }
      const mid = new THREE.Vector2(c.x * px, c.y * px);
      u.uFill.value.set(mid.x + s.fcx, mid.y + s.fcy, s.fill, Math.min(2.5, Math.abs(s.fillV) * 0.004));
      s.lift += ((onBtn ? 1 : 0) - s.lift) * Math.min(1, dt * 7);
      const tx2 = ptr.cx - cr.left - ox, ty2 = -(ptr.cy - cr.top - oy);
      if (s.lift < 0.01) { s.sx = tx2; s.sy2 = ty2; }
      s.sx += (tx2 - s.sx) * Math.min(1, dt * 9);
      s.sy2 += (ty2 - s.sy2) * Math.min(1, dt * 9);
      u.uSwell.value.set(s.sx, s.sy2, s.lift);
      const cx = b.left + b.width / 2 - cr.left - ox, cy = -(b.top + b.height / 2 - cr.top - oy);
      u.uRip.value.set(cx + ptr.rip.dx, cy - ptr.rip.dy, (performance.now() - ptr.rip.at) / 1000);
    } else u.uPill.value.set(0, 0, 0, 0);

    // The tails: inside their halves until the pointer comes near the logo, then the first drop of each chases the
    // drop under the pointer and every other drop chases the one before it in its own tail.
    const head = new THREE.Vector2(s.hx, s.hy);
    drops.forEach((d, i) => {
      const fromLid = i % 2 === 1, j = i >> 1;
      const home = fromLid ? lidHome : baseHome;
      let r = d.r;
      if (d.state === "home") {
        if (!idle) { r = 0; d.p.copy(home); d.v.set(0, 0); }
        else {
          const to = pour ? (j === 0 ? head : drops[i - 2].p) : home;
          const k = pour ? 70 - j * 7 : 26;
          const damp = pour ? 10 : 7;
          d.v.x += ((to.x - d.p.x) * k - d.v.x * damp) * dt;
          d.v.y += ((to.y - d.p.y) * k - d.v.y * damp) * dt;
          d.p.addScaledVector(d.v, dt);
          // back inside its half, a drop rides along with it instead of trailing behind
          if (!pour && d.p.distanceTo(home) < 0.2) { d.p.copy(home); d.v.multiplyScalar(0.5); }
          r = 0.17 * Math.pow(0.86, j) * (fromLid ? 1 - 0.42 * Math.max(0, 1 - d.p.distanceTo(home) / 0.4) : 1);
        }
      } else if (d.state === "merge") r = d.r * Math.sqrt(1 - d.m);
      else if (d.state === "wait") r = 0;
      // A fast drop stretches back along where it came from, and thins to keep its size.
      const tail = d.v.clone().multiplyScalar(d.state === "home" ? -0.03 : -0.045);
      const len = tail.length(), max = d.state === "home" ? 0.5 : 0.9;
      if (len > max) tail.setLength(max);
      u.uDrops.value[i].set(d.p.x, d.p.y, r * (1 - 0.25 * Math.min(1, tail.length() / 0.9)));
      u.uTails.value[i].set(tail.x, tail.y, fromLid && d.state === "home" ? 1 : 0);
    });

    u.uU.value.set(ux, uy);
    u.uM.value.set(mx, my);
    u.uLidB.value = 0.2725 * Math.min(o, 1.3);
    u.uBaseB.value = 0.154 * Math.min(1, o * 3);
    u.uStars.value = THREE.MathUtils.smoothstep(o, 0.45, 1);
    u.uPool.value = s.pool;
    u.uSplit.value = s.split;
    u.uSeam.value = s.seam;
    u.uOpenN.value = THREE.MathUtils.smoothstep(o, 0.04, 0.5);
    u.uLine.value = s.line;
    u.uScale.value.set(sx, s.sy);
    u.uShift.value.set(0, s.shift);
    u.uFade.value = s.fade;
    u.uGlow.value = s.glow;
    if (lid.current.hex !== currentLook().lid) lid.current = { hex: currentLook().lid, tint: hexVec(currentLook().lid) };
    u.uTint.value.lerp(lid.current.tint, Math.min(1, dt * 3));
    u.uGlowCol.value.lerp(lid.current.tint, Math.min(1, dt * 3));
    // On the theme screen the hero waits right above the window: all of it goes on living there, but nothing is drawn.
    if (s.warm && cr.bottom <= 0) return;
    gl.render(scene, camera);
    if (wantsBall()) giveBall(gl.domElement);
    if (!s.warm) { s.warm = true; void compiled(gl.getContext() as WebGL2RenderingContext).then(() => ready("ball")); }
  }, 1); // (above 0: r3f leaves the drawing to this)

  return (
    <mesh frustumCulled={false}>
      <planeGeometry args={[2, 2]} />
      <shaderMaterial vertexShader={vert} fragmentShader={frag} uniforms={uniforms} transparent depthWrite={false} blending={THREE.NoBlending} />
    </mesh>
  );
}

const CAMERA = { position: [0, 0, 1] as [number, number, number] };
const WHEN_SIZED = { scroll: false }; // it doesn't need to know where on the page it is
const SHARP: [number, number] = [1, 2];

// Goes inside the hero, which it covers. `anchor` is the box the capsule sits in. `intro` plays the pour; without it
// the capsule fades in already open. `onOpen` runs when the lid pops, so the page can come in on that beat, and `onFail`
// when this turns out not to draw at all. What moves in it moves in useFrame, so it renders only to start and to rest.
export default memo(function Mark({ intro, anchor, onOpen, onFail }: { intro: boolean; anchor: RefObject<HTMLElement | null>; onOpen: () => void; onFail: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  const [loop, setLoop] = useState<Loop>("never");
  const fine = useSyncExternalStore(onFineness, fineness);
  const ptr = useMemo<Pointer>(() => ({
    cx: -1e4, cy: -1e4, seen: false, live: false, inside: false, scroll: 0, target: null, focus: null, press: 0,
    rip: { dx: 0, dy: 0, at: -1e9 }, pick: () => {},
  }), []);

  useEffect(() => {
    const el = box.current!;
    const hero = el.parentElement!;
    // Over the hero, and over something the metal can take the shape of? Between two words (or just off a link) the
    // shape stays for a few pixels, so the metal slides from one to the next instead of dropping out between them.
    ptr.pick = (under) => {
      const r = el.getBoundingClientRect();
      ptr.inside = ptr.live && !!under && ptr.cx >= r.left && ptr.cx <= r.right && ptr.cy >= r.top && ptr.cy <= r.bottom
        && !under.closest(".nav-wrap, .dl-toast");
      const t = ptr.inside ? under!.closest("[data-metal]") : null;
      if (t && hero.contains(t)) { ptr.target = t; return; }
      if (ptr.target && ptr.inside) {
        const b = ptr.target.getBoundingClientRect();
        const gap = Math.hypot(Math.max(b.left - ptr.cx, 0, ptr.cx - b.right), Math.max(b.top - ptr.cy, 0, ptr.cy - b.bottom));
        if (gap < 28) return;
      }
      ptr.target = null;
    };
    const move = (e: PointerEvent) => {
      ptr.cx = e.clientX; ptr.cy = e.clientY; ptr.seen = true; ptr.scroll = scrollY;
      ptr.live = e.pointerType === "mouse" || e.buttons > 0;
      ptr.pick(e.target as Element);
    };
    const away = () => { ptr.inside = false; ptr.target = null; };
    const up = (e: PointerEvent) => { if (e.pointerType !== "mouse") { ptr.live = false; away(); } };
    // a press on the download button ripples from where it landed; Enter on it ripples from its middle
    const ripple = (btn: Element, x: number, y: number) => {
      const b = btn.getBoundingClientRect();
      ptr.rip = { dx: x - b.left - b.width / 2, dy: y - b.top - b.height / 2, at: performance.now() };
    };
    const down = (e: PointerEvent) => {
      if (!ptr.inside) return;
      ptr.press = performance.now();
      const btn = (e.target as Element).closest?.('.mbtn[data-metal="button"]');
      if (btn) ripple(btn, e.clientX, e.clientY);
    };
    const key = (e: MouseEvent) => {
      const btn = (e.target as Element).closest?.('.mbtn[data-metal="button"]');
      if (btn && e.detail === 0) { const b = btn.getBoundingClientRect(); ripple(btn, b.left + b.width / 2, b.top + b.height / 2); }
    };
    // Tab onto the button or the link and the metal takes its shape too
    const focusIn = (e: FocusEvent) => {
      const t = (e.target as Element).closest?.("[data-metal]");
      ptr.focus = t && t.matches(":focus-visible") ? t : null;
    };
    const focusOut = () => { ptr.focus = null; };
    window.addEventListener("pointermove", move, { passive: true });
    window.addEventListener("pointerdown", down, { passive: true });
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", away);
    document.documentElement.addEventListener("pointerleave", away);
    hero.addEventListener("focusin", focusIn);
    hero.addEventListener("focusout", focusOut);
    hero.addEventListener("click", key);
    return () => {
      hero.classList.remove("poured");
      hero.removeEventListener("click", key);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerdown", down);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", away);
      document.documentElement.removeEventListener("pointerleave", away);
      hero.removeEventListener("focusin", focusIn);
      hero.removeEventListener("focusout", focusOut);
    };
  }, [ptr]);

  useEffect(() => watchLoss(box.current!, onFail), [onFail]);
  useEffect(() => { expect("ball"); return () => ready("ball"); }, []);

  // The page waits for the lid (App.tsx), however long a slow PC takes over the pour. It only goes on without it when this
  // can't be drawn: the browser took its WebGL away, or has painted hundreds of frames without one from here.
  useEffect(() => {
    if (!intro) return;
    const el = box.current!, hero = el.parentElement!;
    let painted = 0, id = 0;
    const lost = () => { if (document.documentElement.classList.contains("opening")) onFail(); };
    const watch = () => {
      if (hero.classList.contains("poured")) return;
      if (++painted > 600) onFail(); else id = requestAnimationFrame(watch);
    };
    id = requestAnimationFrame(watch);
    el.addEventListener("webglcontextlost", lost, true);
    return () => { cancelAnimationFrame(id); el.removeEventListener("webglcontextlost", lost, true); };
  }, [intro, onFail]);

  return (
    <div ref={box} className="mark" aria-hidden="true">
      <Canvas frameloop={loop} resize={WHEN_SIZED} dpr={fine === 1 ? SHARP : Math.min(2, devicePixelRatio) * fine} gl={(own) => {
        try { return new THREE.WebGLRenderer({ ...own, alpha: true, antialias: false, premultipliedAlpha: false }); } catch (e) { onFail(); throw e; }
      }}
        orthographic camera={CAMERA}>
        <Rest near=".hero" onLoop={setLoop} />
        <MarkMesh intro={intro} ptr={ptr} box={box} anchor={anchor} onOpen={onOpen} />
      </Canvas>
    </div>
  );
});
