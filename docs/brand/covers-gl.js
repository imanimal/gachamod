// What the covers (covers.js) draw themselves: the capsule and the keys as solid things under studio light, and the
// scenery behind the menu over the game. Shaders, drawn in tiles so a software renderer gets through them.

const VERTEX = "attribute vec2 p; void main() { gl_Position = vec4(p, 0., 1.); }";
const HEAD = `precision highp float;
uniform vec2 size; uniform float seed;
vec3 lin(vec3 c) { return pow(c, vec3(2.2)); }
mat2 rot(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }
float smax(float a, float b, float k) { float h = max(k - abs(a - b), 0.) / k; return max(a, b) + h * h * k * .25; }
float smin(float a, float b, float k) { return -smax(-a, -b, k); }
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y); }
`;

// Studio light the solid things stand in: a large soft box up left, a strip on the right, the stage's colour from below.
const STUDIO = `uniform vec3 bounce;
float box(vec3 r, vec3 l, vec2 half_, float soft) { vec3 z = normalize(l), x = normalize(cross(vec3(0, 1, 0), z)), y = cross(z, x); float d = dot(r, z); if (d <= 0.) return 0.;
  vec2 q = abs(vec2(dot(r, x), dot(r, y)) / d) - half_; return smoothstep(soft, -soft, max(q.x, q.y)); }
vec3 studio(vec3 r) {
  vec3 c = mix(lin(bounce) * .22 + .09, vec3(.30, .31, .34), smoothstep(-.7, .5, r.y));
  c += vec3(3.4) * box(r, vec3(-.62, .78, .62), vec2(.62, .42), .07);
  c += vec3(1.7) * box(r, vec3(1.3, .28, .25), vec2(.16, 1.1), .06);
  c += vec3(.5) * smoothstep(.55, 1., r.y);
  return c;
}
// the brightest channel is bent and the others follow it, so a colour stays that colour in the light
vec3 bend(vec3 c) { return c * (2.51 * c + .03) / (c * (2.43 * c + .59) + .14); }
vec3 film(vec3 c) { c *= .92; float m = max(max(c.r, c.g), max(c.b, .0001)); c = mix(c * bend(vec3(m)).x / m, bend(c), .28); return pow(clamp(c, 0., 1.), vec3(1. / 2.2)); }
`;

/** The mark as a thing: the silver bowl and the coloured lid, opened. `part` 1 draws only what of the bowl is in front
 *  of whatever comes out of it. */
const CAPSULE = `${HEAD}${STUDIO}
uniform vec3 lid; uniform float open, part, turn, tilt;
vec2 pick(vec2 a, vec2 b) { return a.x < b.x ? a : b; }
float half_(vec3 p) { float r = length(p), shell = abs(r - .94) - .05, d = smax(shell, p.y, .03);
  return smin(d, length(vec2(length(p.xz) - .97, p.y + .05)) - .052, .03); }
vec3 toLid(vec3 p) { vec3 h = vec3(-1., 0., 0.); p -= h; p.xy = rot(open) * p.xy; p += h; p.y -= .012; return p; }
vec2 map(vec3 p) { vec3 q = toLid(p); return pick(vec2(half_(p), 1.), vec2(half_(vec3(q.x, -q.y, q.z)), 2.)); }
vec3 nor(vec3 p) { vec2 e = vec2(.0012, 0); return normalize(vec3(map(p + e.xyy).x - map(p - e.xyy).x, map(p + e.yxy).x - map(p - e.yxy).x, map(p + e.yyx).x - map(p - e.yyx).x)); }
float shade(vec3 p, vec3 l) { float t = .04, s = 1.; for (int i = 0; i < 28; i++) { float d = map(p + l * t).x; s = min(s, 9. * d / t); t += clamp(d, .03, .2); if (s < .01 || t > 3.2) break; } return clamp(s, 0., 1.); }
void main() {
  vec2 uv = (gl_FragCoord.xy - .5 * size) / size.y;
  vec3 ro = vec3(0., 0., 7.6), rd = normalize(vec3(uv * .52, -1.));
  mat2 T = rot(tilt), Y = rot(turn);
  ro.yz = T * ro.yz; rd.yz = T * rd.yz; ro.xz = Y * ro.xz; rd.xz = Y * rd.xz;
  ro += vec3(-.12, .42, 0.);
  float t = 4.6; vec2 h = vec2(1.); bool hit = false;
  for (int i = 0; i < 110; i++) { h = map(ro + rd * t); if (h.x < .0007) { hit = true; break; } t += h.x * .9; if (t > 11.) break; }
  if (!hit) { gl_FragColor = vec4(0.); return; }
  vec3 p = ro + rd * t, n = nor(p), r = reflect(rd, n), q = h.y < 1.5 ? p : toLid(p);
  bool inside = dot(n, normalize(q)) < 0. && length(q) < .93;
  if (part > .5) { vec3 side = normalize(vec3(ro.x, 0., ro.z)); if (h.y > 1.5 || inside || dot(p, side) < 0.) { gl_FragColor = vec4(0.); return; } }
  vec3 key = normalize(vec3(-.55, .85, .62));
  key.xz = Y * key.xz; vec3 rs = r, ns = n; // the light stays with the camera
  rs.xz = rot(-turn) * rs.xz; ns.xz = rot(-turn) * ns.xz;
  float ao = 1.; for (int i = 1; i < 6; i++) { float d = .07 * float(i); ao -= (d - map(p + n * d).x) * 1.15 / float(i); } ao = clamp(ao, .12, 1.);
  float lit = max(dot(n, key), 0.) * shade(p + n * .004, key), wrap = .5 + .5 * ns.y, f = pow(1. - max(dot(n, -rd), 0.), 5.);
  vec3 c;
  if (h.y < 1.5) { vec3 a = vec3(.80, .82, .87); if (inside) a *= .62; c = a * (lit * 1.1 + wrap * .46 + lin(bounce) * .10 * (1. - wrap)) * ao + studio(rs) * mix(.12, .8, f) * ao; }
  else { vec3 a = lin(lid); if (inside) a = mix(a * .42, a * a, .35); c = a * (lit * 1.15 + wrap * .5 + .05) * ao + studio(rs) * mix(.05, .8, f) * ao; }
  gl_FragColor = vec4(film(c), 1.);
}`;

/** Up to three keys of a keyboard in a row, seen from above. `caps`: each key's place across, half width, 1 for the coloured
 *  one. Their letters come from a picture, one cell a key. */
const KEYS = `${HEAD}${STUDIO}
uniform vec3 caps[3]; uniform vec3 face, dark, legend, darkLegend; uniform sampler2D letters; uniform float count, turn, tilt, zoom, press;
vec2 one(vec3 p, vec3 c, float id) {
  p.x -= c.x; p.y += c.z > .5 ? press : 0.;
  float t = clamp(p.y / .62, 0., 1.); vec2 h = vec2(c.y, .5) - .02 - .105 * t * (1.25 - .25 * t);
  vec2 q = abs(p.xz + vec2(0., .025 * t)) - h + .11; float side = length(max(q, 0.)) + min(max(q.x, q.y), 0.) - .11;
  float dish = .62 - .05 * (1. - clamp(p.x * p.x / (h.x * h.x), 0., 1.));
  return vec2(smax(smax(side * .92, (p.y - dish) * .96, .07), -p.y, .03), id);
}
vec2 map(vec3 p) { vec2 a = vec2(9., -1.); for (int i = 0; i < 3; i++) { if (float(i) >= count) break; vec2 b = one(p, caps[i], float(i)); if (b.x < a.x) a = b; } return a; }
vec3 nor(vec3 p) { vec2 e = vec2(.0012, 0); return normalize(vec3(map(p + e.xyy).x - map(p - e.xyy).x, map(p + e.yxy).x - map(p - e.yxy).x, map(p + e.yyx).x - map(p - e.yyx).x)); }
float shade(vec3 p, vec3 l) { float t = .03, s = 1.; for (int i = 0; i < 26; i++) { float d = map(p + l * t).x; s = min(s, 7. * d / t); t += clamp(d, .02, .16); if (s < .01 || t > 2.4) break; } return clamp(s, 0., 1.); }
void main() {
  vec2 uv = (gl_FragCoord.xy - .5 * size) / size.y;
  vec3 ro = vec3(0., 0., 7.), rd = normalize(vec3(uv * zoom, -1.));
  mat2 T = rot(tilt), Y = rot(turn);
  ro.yz = T * ro.yz; rd.yz = T * rd.yz; ro.xz = Y * ro.xz; rd.xz = Y * rd.xz; ro.y += .26;
  float t = 4.5; vec2 h = vec2(1., -1.); bool hit = false;
  for (int i = 0; i < 120; i++) { h = map(ro + rd * t); if (h.x < .0006) { hit = true; break; } t += h.x * .85; if (t > 11.) break; }
  vec3 key = normalize(vec3(-.6, 1., .35)); key.xz = Y * key.xz;
  if (!hit) { // only the shadow on the ground
    float g = -ro.y / rd.y; if (g < 0.) { gl_FragColor = vec4(0.); return; }
    vec3 p = ro + rd * g; float d = map(p + vec3(0, .02, 0)).x, s = (1. - shade(p + vec3(0, .01, 0), key)) * .4 + .5 * exp(-d * 7.);
    gl_FragColor = vec4(0., 0., 0., clamp(s, 0., .8) * smoothstep(.95, .1, d)); return; }
  vec3 p = ro + rd * t, n = nor(p), r = reflect(rd, n), cap = h.y < .5 ? caps[0] : h.y < 1.5 ? caps[1] : caps[2];
  vec3 rs = r; rs.xz = rot(-turn) * rs.xz;
  bool main_ = cap.z > .5; vec3 a = lin(main_ ? face : dark);
  if (n.y > .75) { vec2 w = vec2(p.x - cap.x, p.z + .025) / .74 + .5; if (w.x > 0. && w.x < 1. && w.y > 0. && w.y < 1.) { float ink = texture2D(letters, vec2((w.x + h.y) / 3., w.y)).a; a = mix(a, lin(main_ ? legend : darkLegend), ink); } }
  float ao = 1.; for (int i = 1; i < 6; i++) { float d = .06 * float(i); ao -= (d - map(p + n * d).x) * 1.1 / float(i); } ao = clamp(ao, .15, 1.) * mix(.62, 1., smoothstep(0., .35, p.y));
  float lit = max(dot(n, key), 0.) * shade(p + n * .004, key), f = pow(1. - max(dot(n, -rd), 0.), 5.);
  vec3 c = a * (lit * 1.05 + (.5 + .5 * n.y) * .45 + .04) * ao + studio(rs) * mix(.035, .5, f) * ao;
  gl_FragColor = vec4(film(c), 1.);
}`;

/** Somewhere a game could be played: hills by the water, or a city in the evening. Nobody's, and out of focus. */
const LAND = `${HEAD}
uniform vec3 top, low, sun, near, far; uniform vec2 at;
float fbm(vec2 p) { float a = .5, s = 0.; for (int i = 0; i < 6; i++) { s += a * noise(p); p = mat2(1.6, 1.2, -1.2, 1.6) * p; a *= .48; } return s; }
float ground(vec2 p) { float v = fbm(p * .16 + seed); return (v - .42) * 9. * smoothstep(2., 26., p.y) + (fbm(p * .5 + seed) - .5) * 1.1 - .7 + smoothstep(1.5, 7., abs(p.x + .8)) * 1.1; }
vec3 sky(vec3 d) { float y = clamp(d.y * 2.1, 0., 1.); vec3 c = mix(lin(low), lin(top), pow(y, .7)); vec3 s = normalize(vec3(at, 1.)); float g = max(dot(d, s), 0.);
  c += lin(sun) * (pow(g, 9.) * .35 + pow(g, 90.) * .7 + smoothstep(.9994, .9998, g) * 2.);
  vec2 q = d.xz / max(d.y + .12, .05); c = mix(c, lin(sun) * .55 + lin(low) * .6, smoothstep(.5, .85, fbm(q * vec2(.9, 1.6) + seed)) * .55 * smoothstep(.02, .3, d.y)); return c; }
void main() {
  vec2 uv = (gl_FragCoord.xy - .5 * size) / size.y; vec3 ro = vec3(0., 1.25, 0.), rd = normalize(vec3(uv.x, uv.y - .02, 1.05));
  float t = .4; bool hit = false; for (int i = 0; i < 170; i++) { vec3 p = ro + rd * t; float d = p.y - max(ground(p.xz), -.62); if (d < .002 * t) { hit = true; break; } t += max(d * .42, .012 * t * .5); if (t > 90.) break; }
  vec3 c = sky(rd);
  if (hit) { vec3 p = ro + rd * t; float e = .02 * t; vec3 n = normalize(vec3(ground(p.xz - vec2(e, 0)) - ground(p.xz + vec2(e, 0)), 2. * e, ground(p.xz - vec2(0, e)) - ground(p.xz + vec2(0, e))));
    vec3 l = normalize(vec3(at.x, max(at.y, .25), .55)), g;
    if (p.y < -.6) { vec3 r = reflect(rd, normalize(vec3((noise(p.xz * vec2(3., 9.)) - .5) * .07, 1., (noise(p.xz * vec2(2., 11.) + 9.) - .5) * .1))); g = sky(vec3(r.x, abs(r.y), r.z)) * .8; }
    else { float rock = smoothstep(.85, .62, n.y); g = mix(lin(near), lin(far), rock) * (.35 + 1.25 * max(dot(n, l), 0.)) * (.75 + .5 * noise(p.xz * 6.)); g += lin(sun) * .25 * pow(max(dot(n, l), 0.), 4.); }
    c = mix(g, sky(normalize(vec3(rd.x, .04, rd.z))), 1. - exp(-t * .028)); }
  c = c / (1. + c * .28); gl_FragColor = vec4(pow(c, vec3(1. / 2.2)), 1.);
}`;
const CITY = `${HEAD}
uniform vec3 top, low, sun, near, far; uniform vec2 at;
vec3 sky(vec3 d) { float y = clamp(d.y * 1.7, 0., 1.); vec3 c = mix(lin(low), lin(top), pow(y, .6)); float g = max(dot(d, normalize(vec3(at, 1.))), 0.); return c + lin(sun) * (pow(g, 7.) * .4 + pow(g, 60.) * .7); }
vec4 cell(vec2 id) { float street = step(abs(id.x + .5), 1.); float h = mix(2. + 9. * pow(hash(id + seed), 2.2), 0., street); return vec4(h, .36 + .1 * hash(id + 3.), hash(id + 7.), street); }
void main() {
  vec2 uv = (gl_FragCoord.xy - .5 * size) / size.y; vec3 ro = vec3(-.15, 1.15, 0.), rd = normalize(vec3(uv.x, uv.y + .16, .95));
  float t = 0.; vec3 c = sky(rd), n = vec3(0.); bool hit = false; vec4 k = vec4(0.); vec3 p = ro; vec2 id = floor(ro.xz / 2.6);
  vec2 inv = 1. / rd.xz, st = sign(rd.xz); // cell by cell along the ray
  for (int i = 0; i < 70; i++) { k = cell(id); vec2 m = (id + .5) * 2.6; vec2 w = vec2(k.y * 2.6);
    if (k.x > 0.) { vec3 b = vec3(w.x, k.x * .5, w.y), o = ro - vec3(m.x, k.x * .5, m.y), iv = 1. / rd, a1 = -iv * o - abs(iv) * b, a2 = -iv * o + abs(iv) * b; float tn = max(max(a1.x, a1.y), a1.z), tf = min(min(a2.x, a2.y), a2.z);
      if (tn < tf && tf > 0. && tn > 0.) { t = tn; hit = true; n = -sign(rd) * step(a1.yzx, a1.xyz) * step(a1.zxy, a1.xyz); break; } }
    vec2 e = ((id + max(st, 0.)) * 2.6 - ro.xz) * inv; if (e.x < e.y) { id.x += st.x; t = e.x; } else { id.y += st.y; t = e.y; } if (t > 95.) break; }
  float floor_ = rd.y < 0. ? -ro.y / rd.y : 1e5; float fogT = t;
  if (floor_ < (hit ? t : 90.)) { p = ro + rd * floor_; fogT = floor_; vec3 r = vec3(rd.x, -rd.y, rd.z); c = sky(r) * .32 + lin(near) * .2; float glow = exp(-abs(p.x + .1) * .7); c += lin(sun) * .22 * glow * (.6 + .6 * noise(p.xz * vec2(1., 5.))); hit = true; }
  else if (hit) { p = ro + rd * t; vec2 q = abs(n.y) > .5 ? p.xz : vec2(abs(n.x) > .5 ? p.z : p.x, p.y); vec2 g = q * vec2(3.2, 2.6), w = floor(g), f = fract(g);
    c = mix(lin(near), lin(far), k.z * .8) * (.35 + .8 * max(dot(n, normalize(vec3(at.x, .7, .2))), 0.) + .25 * abs(n.x));
    if (abs(n.y) < .5) { float on = step(.52, hash(w + id * 13.)), pane = smoothstep(.12, .2, f.x) * smoothstep(.88, .8, f.x) * smoothstep(.18, .26, f.y) * smoothstep(.84, .76, f.y); c = mix(c, lin(sun) * (1.1 + 1.6 * hash(w + 4.)), on * pane); } }
  if (hit) c = mix(c, sky(normalize(vec3(rd.x, .05, rd.z))), 1. - exp(-fogT * .034));
  c = c / (1. + c * .22); gl_FragColor = vec4(pow(c, vec3(1. / 2.2)), 1.);
}`;

const KIND = { capsule: CAPSULE, keys: KEYS, land: LAND, city: CITY };
const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);

/** Draws one of them into a canvas of `w` by `h`, worked out `fine` times as large. Colours and numbers go to the shader by
 *  name; `letters` is a canvas. */
export async function paint(kind, w, h, set, fine = 2) {
  const big = Object.assign(document.createElement("canvas"), { width: w * fine, height: h * fine });
  const gl = big.getContext("webgl", { preserveDrawingBuffer: true, antialias: false, premultipliedAlpha: true });
  const program = gl.createProgram();
  for (const [type, code] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, KIND[kind]]]) {
    const s = gl.createShader(type);
    gl.shaderSource(s, code); gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(`${kind}: ${gl.getShaderInfoLog(s)}`);
    gl.attachShader(program, s);
  }
  gl.bindAttribLocation(program, 0, "p"); gl.linkProgram(program); gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  const at = (n) => gl.getUniformLocation(program, n);
  gl.uniform2f(at("size"), big.width, big.height);
  for (const [name, v] of Object.entries(set)) {
    if (v instanceof HTMLCanvasElement) { gl.bindTexture(gl.TEXTURE_2D, gl.createTexture()); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, v);
      for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR); gl.uniform1i(at(name), 0);
    } else if (typeof v === "string") gl.uniform3fv(at(name), rgb(v));
    else if (typeof v === "number") gl.uniform1f(at(name), v);
    else if (Array.isArray(v[0])) gl.uniform3fv(at(name), v.flat());
    else gl.uniform2fv(at(name), v);
  }
  gl.enable(gl.SCISSOR_TEST);
  const tile = 320, pixel = new Uint8Array(4);
  for (let y = 0; y < big.height; y += tile) for (let x = 0; x < big.width; x += tile) {
    gl.scissor(x, y, tile, tile); gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.readPixels(x, y, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel); // waits for the tile
    if (x === 0) await new Promise((r) => setTimeout(r));
  }
  const small = Object.assign(document.createElement("canvas"), { width: w, height: h }), c = small.getContext("2d");
  c.imageSmoothingQuality = "high"; c.drawImage(big, 0, 0, w, h);
  gl.getExtension("WEBGL_lose_context")?.loseContext();
  return small;
}
