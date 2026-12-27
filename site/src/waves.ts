import { compiled } from "./compiled";

// The moving colour behind the page: a sheet of waves in three colours, seen from behind, with grain over it. It's the
// picture of @shadergradient/react (waterPlane, "3d" light, grain on), drawn with two small shaders of its own: the
// library's compiled for a second in Firefox, in the middle of the opening, and again whenever React touched it.

const NOISE = /* glsl */ `
vec3 mod289(vec3 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
vec4 mod289(vec4 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
vec4 permute(vec4 x) { return mod289(((x * 34.0) + 1.0) * x); }
vec4 taylorInvSqrt(vec4 r) { return 1.79284291400159 - 0.85373472095314 * r; }
vec3 fade(vec3 t) { return t * t * t * (t * (t * 6.0 - 15.0) + 10.0); }
// classic Perlin noise by Stefan Gustavson (MIT)
float cnoise(vec3 P) {
  vec3 Pi0 = floor(P), Pi1 = Pi0 + vec3(1.0);
  Pi0 = mod289(Pi0); Pi1 = mod289(Pi1);
  vec3 Pf0 = fract(P), Pf1 = Pf0 - vec3(1.0);
  vec4 ix = vec4(Pi0.x, Pi1.x, Pi0.x, Pi1.x), iy = vec4(Pi0.yy, Pi1.yy), iz0 = Pi0.zzzz, iz1 = Pi1.zzzz;
  vec4 ixy = permute(permute(ix) + iy), ixy0 = permute(ixy + iz0), ixy1 = permute(ixy + iz1);
  vec4 gx0 = ixy0 * (1.0 / 7.0), gy0 = fract(floor(gx0) * (1.0 / 7.0)) - 0.5;
  gx0 = fract(gx0);
  vec4 gz0 = vec4(0.5) - abs(gx0) - abs(gy0), sz0 = step(gz0, vec4(0.0));
  gx0 -= sz0 * (step(0.0, gx0) - 0.5); gy0 -= sz0 * (step(0.0, gy0) - 0.5);
  vec4 gx1 = ixy1 * (1.0 / 7.0), gy1 = fract(floor(gx1) * (1.0 / 7.0)) - 0.5;
  gx1 = fract(gx1);
  vec4 gz1 = vec4(0.5) - abs(gx1) - abs(gy1), sz1 = step(gz1, vec4(0.0));
  gx1 -= sz1 * (step(0.0, gx1) - 0.5); gy1 -= sz1 * (step(0.0, gy1) - 0.5);
  vec3 g000 = vec3(gx0.x, gy0.x, gz0.x), g100 = vec3(gx0.y, gy0.y, gz0.y), g010 = vec3(gx0.z, gy0.z, gz0.z), g110 = vec3(gx0.w, gy0.w, gz0.w);
  vec3 g001 = vec3(gx1.x, gy1.x, gz1.x), g101 = vec3(gx1.y, gy1.y, gz1.y), g011 = vec3(gx1.z, gy1.z, gz1.z), g111 = vec3(gx1.w, gy1.w, gz1.w);
  vec4 norm0 = taylorInvSqrt(vec4(dot(g000, g000), dot(g010, g010), dot(g100, g100), dot(g110, g110)));
  g000 *= norm0.x; g010 *= norm0.y; g100 *= norm0.z; g110 *= norm0.w;
  vec4 norm1 = taylorInvSqrt(vec4(dot(g001, g001), dot(g011, g011), dot(g101, g101), dot(g111, g111)));
  g001 *= norm1.x; g011 *= norm1.y; g101 *= norm1.z; g111 *= norm1.w;
  vec4 n0 = vec4(dot(g000, Pf0), dot(g100, vec3(Pf1.x, Pf0.yz)), dot(g010, vec3(Pf0.x, Pf1.y, Pf0.z)), dot(g110, vec3(Pf1.xy, Pf0.z)));
  vec4 n1 = vec4(dot(g001, vec3(Pf0.xy, Pf1.z)), dot(g101, vec3(Pf1.x, Pf0.y, Pf1.z)), dot(g011, vec3(Pf0.x, Pf1.yz)), dot(g111, Pf1));
  vec3 f = fade(Pf0);
  vec4 nz = mix(n0, n1, f.z);
  vec2 nyz = mix(nz.xy, nz.zw, f.y);
  return 2.2 * mix(nyz.x, nyz.y, f.x);
}`;

// the sheet: a 10 by 10 plane pushed up and down by noise
const WAVE_VERT = /* glsl */ `#version 300 es
in vec2 at;
uniform mat4 view;
uniform float time;
out vec3 pos;
${NOISE}
void main() {
  vec3 p = vec3(at, 0.0);
  pos = p + vec3(0.0, 0.0, 0.75 * cnoise(0.43 * p * 1.3 + time) * 2.2);
  gl_Position = view * vec4(pos, 1.0);
}`;
const WAVE_FRAG = /* glsl */ `#version 300 es
precision highp float;
in vec3 pos;
uniform vec3 c[9];     // three looks of three colours, each over the one before
uniform vec4 front[2]; // how far the second and the third have come (dot.ts): where from, how far, how wide the edge is; the last is 1 while it's on its way
uniform vec2 px;       // the window's pixels for one of these
out vec4 color;
vec3 look(int i) { return mix(mix(c[i], c[i + 1], smoothstep(-3.0, 3.0, pos.x)), c[i + 2], pos.z); }
// it comes along the lower edge and then up, as the metal's wave does, on the swell of the sheet
float over(vec4 f) {
  float d = abs(gl_FragCoord.x * px.x - f.x) + gl_FragCoord.y * px.y + pos.z * 0.2 * f.z * smoothstep(0.0, f.z, f.y);
  return f.w > 0.5 ? 1.0 - smoothstep(f.y - f.z, f.y, d) : 1.0;
}
void main() { color = vec4(mix(mix(look(0), look(3), over(front[0])), look(6), over(front[1])) * 0.88, 1.0); }`;

// The grain: every channel is broken into dots two pixels apart on a turned and jittered grid, the brighter the larger
// (three.js's HalftoneShader with a radius of 2).
const FULL_VERT = /* glsl */ `#version 300 es
in vec2 at;
out vec2 uv;
void main() { uv = at * 0.5 + 0.5; gl_Position = vec4(at, 0.0, 1.0); }`;
const GRAIN_FRAG = /* glsl */ `#version 300 es
precision highp float;
in vec2 uv;
uniform sampler2D picture;
uniform vec2 size;
out vec4 color;
const float R = 2.0;
float rand(vec2 seed) { return fract(sin(dot(seed, vec2(12.9898, 78.233))) * 43758.5453); }
float dotAt(vec2 c, vec2 p, int ch) {
  float d = pow(abs(texture(picture, c / size)[ch]), 1.125) * R - length(c - p);
  return clamp(d, 0.0, 1.0);
}
float dots(vec2 p, vec2 n, int ch) {
  float along = dot(n, p), across = n.x * p.y - n.y * p.x;
  float a = mod(abs(along), R), b = mod(length(p - n * along), R);
  float aDir = along < 0.0 ? 1.0 : -1.0, bDir = across < 0.0 ? 1.0 : -1.0;
  float aOff = (a < R * 0.5 ? -a : R - a) * aDir, bOff = (b < R * 0.5 ? -b : R - b) * bDir;
  vec2 q = p - n * aOff + vec2(n.y, -n.x) * bOff;
  float turn = rand(floor(q)) * 6.28318531;
  q += vec2(cos(turn), sin(turn)) * R * 0.25;
  vec2 s = n * aDir * (a < R * 0.5 ? R : -R), t = vec2(n.y, -n.x) * bDir * (b < R * 0.5 ? R : -R);
  return min(dotAt(q, p, ch) + dotAt(q - s, p, ch) + dotAt(q + t, p, ch) + dotAt(q - s + t, p, ch), 1.0);
}
void main() {
  vec2 p = uv * size - (uv * 2.0 - 1.0) * 3.0;
  vec3 base = texture(picture, uv).rgb;
  vec3 g = vec3(dots(p, vec2(0.96592583, 0.25881905), 0), dots(p, vec2(0.8660254, 0.5), 1), dots(p, vec2(0.70710678), 2));
  g *= vec3(notEqual(base, vec3(0.0)));
  color = vec4(g, 1.0); // (black is black, and not a hole that shows the page's grey)
}`;

const SHADERS = { wave: [WAVE_VERT, WAVE_FRAG], grain: [FULL_VERT, GRAIN_FRAG] } as const;

const link = (gl: WebGL2RenderingContext, [vert, frag]: readonly [string, string]) => {
  const program = gl.createProgram();
  for (const [type, source] of [[gl.VERTEX_SHADER, vert], [gl.FRAGMENT_SHADER, frag]] as const) {
    const shader = gl.createShader(type)!;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.bindAttribLocation(program, 0, "at");
  gl.linkProgram(program);
  return program;
};

const SIDE = 192; // the sheet's squares along a side
const DEG = Math.PI / 180;
/** The camera and the sheet's place: it's turned and moved a little to one side, and seen from behind. */
function viewOf(aspect: number): Float32Array {
  const f = 1 / Math.tan(22.5 * DEG), near = 0.1, far = 1000, cy = Math.cos(10 * DEG), sy = Math.sin(10 * DEG), cz = Math.cos(50 * DEG), sz = Math.sin(50 * DEG);
  // where the sheet's x, y, z and middle end up in the world
  const world = [[cy * cz, sz, -sy * cz], [-cy * sz, cz, sy * sz], [sy, 0, cy], [-0.6, 0, 0]];
  return new Float32Array(world.flatMap(([x, y, z], i) => {
    const vx = -x, vz = -z - (i === 3 ? 3.4 : 0); // the camera looks at the middle from 3.4 behind it
    return [vx * f / aspect, y * f, vz * (far + near) / (near - far) + (i === 3 ? 2 * far * near / (near - far) : 0), -vz];
  }));
}

/** `colours`: the 27 numbers of three looks, `front`: eight for the edges between them, `across`: the window's width and height. */
export interface Waves { size: (width: number, height: number) => void; draw: (time: number, colours: number[], front: number[], across: [number, number]) => void }

/** Gets the shaders ready on `gl`, without stopping the page. */
export async function makeWaves(gl: WebGL2RenderingContext): Promise<Waves> {
  const wave = link(gl, SHADERS.wave), grain = link(gl, SHADERS.grain);
  await compiled(gl);
  for (const p of [wave, grain]) if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p) ?? "The background's shaders don't work here");
  const at = (p: WebGLProgram, name: string) => gl.getUniformLocation(p, name);
  const u = { view: at(wave, "view"), time: at(wave, "time"), c: at(wave, "c"), front: at(wave, "front"), px: at(wave, "px"), picture: at(grain, "picture"), size: at(grain, "size") };

  const points = new Float32Array((SIDE + 1) ** 2 * 2), corners = new Uint16Array(SIDE * SIDE * 6);
  for (let y = 0, i = 0; y <= SIDE; y++) for (let x = 0; x <= SIDE; x++) { points[i++] = x / SIDE * 10 - 5; points[i++] = 5 - y / SIDE * 10; }
  for (let y = 0, i = 0; y < SIDE; y++) for (let x = 0; x < SIDE; x++) {
    const a = x + (SIDE + 1) * y, b = a + SIDE + 1;
    corners.set([a, b, a + 1, b, b + 1, a + 1], i);
    i += 6;
  }
  const shape = (data: Float32Array, index?: Uint16Array) => {
    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    if (index) { gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, index, gl.STATIC_DRAW); }
    return vao;
  };
  const sheet = shape(points, corners), full = shape(new Float32Array([-1, 3, -1, -1, 3, -1]));

  const picture = gl.createTexture(), depth = gl.createRenderbuffer(), target = gl.createFramebuffer();
  let w = 0, h = 0;
  return {
    size(width, height) {
      if (width === w && height === h) return;
      w = width; h = height;
      gl.bindTexture(gl.TEXTURE_2D, picture);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
      gl.bindRenderbuffer(gl.RENDERBUFFER, depth);
      gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, w, h);
      gl.bindFramebuffer(gl.FRAMEBUFFER, target);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, picture, 0);
      gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, depth);
      gl.useProgram(wave);
      gl.uniformMatrix4fv(u.view, false, viewOf(w / h));
    },
    draw(time, colours, front, across) {
      gl.viewport(0, 0, w, h);
      gl.bindFramebuffer(gl.FRAMEBUFFER, target);
      gl.enable(gl.DEPTH_TEST);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.useProgram(wave);
      gl.uniform1f(u.time, time * 0.12);
      gl.uniform3fv(u.c, colours);
      gl.uniform4fv(u.front, front);
      gl.uniform2f(u.px, across[0] / w, across[1] / h);
      gl.bindVertexArray(sheet);
      gl.drawElements(gl.TRIANGLES, corners.length, gl.UNSIGNED_SHORT, 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.disable(gl.DEPTH_TEST);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.useProgram(grain);
      gl.uniform2f(u.size, w, h);
      gl.bindTexture(gl.TEXTURE_2D, picture);
      gl.bindVertexArray(full);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
  };
}
