/** The logo's metal, for the shaders that draw it in large amounts (Mark.tsx, liquid.ts). Its bands are fixed to the page, not to
 *  what wears them, so they read as reflections: they stay put while the metal moves under them, and run on from one piece
 *  into the next. `w` is the place on the page in logo units from the logo's centre, y up. */
export const BANDS = /* glsl */ `
float smin(float a, float b, float k) { float h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }
float bandS(vec2 w, vec3 nrm) {
  vec2 dir = vec2(cos(1.22), sin(1.22));
  float s = dot(w, dir) * 0.6 + nrm.x * 0.9 + nrm.y * 0.55;
  return s + 0.06 * sin(w.y * 3.2) + 0.04 * sin(w.x * 5.0);
}
// The face of the drop, the ring and the download button (liquid.ts): full chrome where the surface curves, bright silver where it's flat.
float crest(float x) { return smoothstep(0.12, 0.92, pow(0.5 + 0.5 * cos(6.2831 * x), 1.25)); }
// low: how dark the curved parts get (the button's outline on its own keeps them lighter, so it reads as one line).
vec3 face(vec2 w, vec3 n, float bevel, float low) {
  float s = bandS(w, n) * 2.1;
  float shift = 0.01 + 0.03 * bevel;
  vec3 c = vec3(crest(s + shift), crest(s), crest(s - shift));
  float curve = clamp(bevel * 1.4 + (1.0 - n.z) * 6.0, 0.0, 1.0);
  curve *= curve;
  vec3 col = mix(vec3(mix(0.8, low, curve)), vec3(1.0), c);
  col *= 0.74 + 0.3 * n.z;
  col += pow(max(1.0 - n.z, 0.0), 3.0) * 0.5;
  return col * vec3(0.93, 0.95, 1.0);
}
// The same metal in small amounts: round and smooth, dark below, with one highlight. The bands would cut it into facets.
// n points away from it.
vec3 drip(vec3 n, vec3 tinted, float shines) {
  float sky = smoothstep(-0.75, 1.0, n.y * 0.7 - n.x * 0.3 + n.z * 0.35);
  float shine = smoothstep(0.86, 0.985, dot(n, vec3(-0.40, 0.46, 0.793))) * shines;
  return tinted * mix(0.24, 0.98, sky) + shine * 0.95;
}`;
