// Short looping clips for the site's feature cards, recorded from the app's browser demo. Each is the same crop as its
// still (CROPS in pictures.mjs), so it plays exactly over it. Needs Chrome and nothing else: Chrome's own H.264 encoder
// (WebCodecs) makes the video and writeMp4 below wraps it.
//
//   npx vite --port 1453 --strictPort            the demo, in another terminal, from the repo's root
//   node site/scripts/clips.mjs                  everything
//   node site/scripts/clips.mjs swap gi          only what the words match: a card, a game or card-game
//   node site/scripts/clips.mjs --frames <dir>   also saves a sheet of frames per clip there, to look through
//
// Opens the demo the way pictures.mjs does, then stops the page's clock (CLOCK) and takes the clip one frame at a time: the
// clock moves on a thirtieth of a second, the mouse goes where the clip's steps say, and the crop is photographed. So a
// clip comes out the same on a busy PC, only later. The pointer is drawn in afterwards. The last moment fades back into
// the first frame so it loops. Writes <card>-<game>.mp4 to site/src/clips, where the page finds it by name; a card
// without a clip shows its still. Whose mods come by in each goes to shown.json there, for the credits
// (docs/brand/credits.mjs).
//
// Look at the sheets before publishing: every mod in a frame has to be fully dressed.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { GAMES, SITE, STILL, js, launch, openApp, settle, sleep } from "./demo.mjs";
import { CROPS, sizeOf } from "./pictures.mjs";
import { keep, look } from "../../docs/brand/shown.mjs";

const OUT = join(SITE, "src/clips");
const FPS = 30, FADE = 0.4, SCALE = 2;
const args = process.argv.slice(2);
const at = args.indexOf("--frames");
const SHEETS = at >= 0 ? args.splice(at, 2)[1] : null;

// the demo asks to pick among a mod's files on one download in four, at random: not here
const oneFile = (c) => c.js("(() => { const r = Math.random; Math.random = () => 0.9 + r() * 0.1; })()");

// Each clip: the card it's for, where the pointer rests (page pixels from the crop's corner; out of sight, under it), `prep` run before recording
// and `run`, the recorded steps (it gets the game). In the steps a target is { sel, text, nth }: the nth visible element matching the
// selector whose text contains `text`.
const CLIPS = [
  {
    name: "install", from: [330, 430], prep: oneFile,
    async run(c) {
      await c.wait(500);
      await c.move({ sel: ".gb-card", nth: 1 });
      await c.click({ sel: ".gb-card:hover .gb-card-quick" });
      await c.nudge(-60, 50);
      await c.watch("/Installed/.test([...document.querySelectorAll('.gb-card')][1]?.textContent ?? '')", 1.8);
      await c.wait(1100);
    },
  },
  {
    name: "swap", from: [300, 520],
    // stay open after a pick, so the clip shows the change instead of the menu closing
    prep: (c) => c.js(`(() => { const box = [...document.querySelectorAll("label")].find((l) => l.textContent.includes("Close after picking"));
      const input = box?.querySelector("input"); if (input?.checked) input.click(); })()`),
    async run(c) {
      await c.wait(500);
      const skin = ".ov-tile:not(.ov-off)";
      await c.click({ sel: skin, nth: 1 });
      await c.wait(1100);
      // the one under the first, since the third can be outside the crop
      await c.click({ sel: skin, nth: await c.js(`(([a, ...more]) => 1 + more.findIndex((e) => e.getBoundingClientRect().y > a.getBoundingClientRect().bottom))([...document.querySelectorAll("${skin}")])`) });
      await c.wait(1100);
      await c.click({ sel: skin, nth: 0 });
      await c.wait(700);
    },
  },
  {
    name: "fix", from: [430, 600], prep: oneFile,
    async run(c, game) {
      const cards = await c.js("document.querySelectorAll('.fix-card').length");
      await c.wait(600);
      if (STILL.includes(game)) {
        // no game update to fix here: a file that is only partly there, then two mods of one character
        await c.click({ sel: ".fix-card .btn", text: "Download again" });
        await c.watch(`document.querySelectorAll('.fix-card').length < ${cards}`, 2.2);
        await c.wait(500);
        await c.click({ sel: ".fix-card .btn", text: "Choose one" });
        await c.wait(1000);
        await c.click({ sel: ".drawer .btn", text: "Keep this one" });
        await c.watch(`!document.querySelector('.drawer') && document.querySelectorAll('.fix-card').length < ${cards - 1}`, 1.2);
        await c.wait(1100);
        return;
      }
      // one, then the rest, then what was done
      await c.click({ sel: ".fix-card .btn", text: "Fix", nth: 1 });
      await c.watch(`document.querySelectorAll('.fix-card').length < ${cards}`, 1.7);
      await c.wait(450);
      await c.click({ sel: "main.view button", text: "Fix all" });
      await c.watch("!document.querySelector('.fix-card')", 2.2);
      await c.wait(450);
      await c.click({ sel: ".fix-tools button", text: "History" });
      await c.watch(`document.querySelectorAll('.fix-card').length === ${cards}`, 0.5);
      await c.wait(1900);
    },
  },
  {
    name: "move", from: [380, 300],
    // the row for all of them, over the crop, has less to say afterwards: the others stay where they are
    prep: (c) => c.js("(() => { const e = document.querySelector('.tp-imm-game'); e.style.minHeight = e.getBoundingClientRect().height + 'px'; })()"),
    async run(c, game) {
      await c.wait(600);
      // Silver Palace's first one, Aurora Launcher, brings a zoom of 125% along, which would enlarge the picture
      await c.click({ sel: "button", text: "Bring in", nth: game === "sp" ? 2 : 1 });
      await c.nudge(-150, 60);
      await c.watch("![...document.querySelectorAll('main.view button')].some((b) => /Bringing/.test(b.textContent) || b.getAttribute('aria-busy') === 'true')", 1.8);
      await c.wait(1500);
    },
  },
  {
    name: "drag", from: [330, 290],
    // the still's own drag finds a mod the profile doesn't have; let go of it without dropping, then record the same one
    async prep(c, page) {
      this.card = page.held;
      await c.js('document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))');
      await page.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: 4, y: 4, button: "left", buttons: 0, clickCount: 1 });
    },
    async run(c) {
      await c.wait(300);
      await c.press({ sel: "main.view .mod-card", nth: this.card });
      await c.move({ sel: ".side-p", nth: 1 }, 1100);
      await c.wait(900);
      await c.release();
      await c.wait(900);
    },
  },
];

const wanted = (name, game) => {
  const games = args.filter((w) => w === "default" || GAMES.some((g) => g.id === w)), names = args.filter((w) => CLIPS.some((c) => c.name === w));
  return !args.length || args.includes(`${name}-${game}`) || ((games.length || names.length) && (!games.length || games.includes(game)) && (!names.length || names.includes(name)));
};

/** Runs before the app. Once `__clock.stop()` is called, timers, animation frames, performance.now, Date.now and CSS
 *  animations only move when `__clock.tick(ms)` says so. */
const CLOCK = `(() => {
  const real = { now: performance.now.bind(performance), date: Date.now, timeout: window.setTimeout.bind(window), clear: window.clearTimeout.bind(window), interval: window.setInterval.bind(window), clearInterval: window.clearInterval.bind(window), raf: window.requestAnimationFrame.bind(window), cancel: window.cancelAnimationFrame.bind(window) };
  let stopped = false, now = 0, dateAt = 0, startAt = 0, id = 1e9, jobs = [], paints = [];
  const seen = new Map(), drop = (n) => { jobs = jobs.filter((j) => j.id !== n); };
  performance.now = () => (stopped ? now : real.now());
  Date.now = () => (stopped ? dateAt + now - startAt : real.date());
  const later = (every) => (f, ms = 0, ...more) => { if (!stopped) return (every ? real.interval : real.timeout)(f, ms, ...more); jobs.push({ id: ++id, at: now + Math.max(ms, 1), every: every && Math.max(ms, 1), run: () => f(...more) }); return id; };
  window.setTimeout = later(false); window.setInterval = later(true);
  window.clearTimeout = (n) => { drop(n); real.clear(n); }; window.clearInterval = (n) => { drop(n); real.clearInterval(n); };
  window.requestAnimationFrame = (f) => { if (!stopped) return real.raf(f); paints.push({ id: ++id, f }); return id; };
  window.cancelAnimationFrame = (n) => { paints = paints.filter((p) => p.id !== n); real.cancel(n); };
  // animations started since the last look wait at their start; the others go to where the clock is
  const animate = () => { for (const a of document.getAnimations()) {
    if (!seen.has(a)) { a.pause(); seen.set(a, { from: now, at: Number(a.currentTime) || 0 }); }
    const s = seen.get(a), t = s.at + now - s.from, end = a.effect?.getComputedTiming().endTime ?? Infinity;
    if (t >= end) { a.finish(); seen.delete(a); } else a.currentTime = t;
  } };
  const settle = () => new Promise((r) => real.timeout(r, 8));
  window.__clock = {
    stop() { startAt = now = real.now(); dateAt = real.date(); stopped = true; animate(); },
    async tick(ms) {
      now += ms;
      for (let due; (due = jobs.filter((j) => j.at <= now).sort((a, b) => a.at - b.at)[0]);) { if (due.every) due.at += due.every; else drop(due.id); due.run(); }
      const list = paints; paints = [];
      for (const p of list) p.f(now);
      animate();
      await settle();
      animate();
    },
  };
})()`;

/** Where a target is: the nth visible element matching the selector whose text contains `text`. */
const RECT = `(({ sel, text, nth = 0 }) => {
  const visible = (e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(e).visibility !== "hidden"; };
  const r = [...document.querySelectorAll(sel)].filter((e) => visible(e) && (!text || e.textContent.includes(text)))[nth]?.getBoundingClientRect();
  return r ? [r.left + r.width / 2, r.top + r.height / 2] : null;
})`;

/** The steps a clip's prep and run get. `corner`: the crop's place on the page, `box` its size. Each step adds frames:
 *  [picture, the mouse's x and y from the corner, whether its button is down], and what comes by to `seen`. */
function steps(page, clip, corner, box, frames, seen) {
  let at = [corner[0] + clip.from[0], corner[1] + clip.from[1]], held = false;
  const mouse = (type, extra = {}) => page.send("Input.dispatchMouseEvent", { type, x: at[0], y: at[1], button: held ? "left" : "none", buttons: held ? 1 : 0, ...extra });
  const frame = async () => {
    await page.js(`__clock.tick(${1000 / FPS})`);
    // six times a second: asking takes as long as the picture, and nothing comes by faster
    if (frames.length % 5 === 0) for (const { id } of await look(page, { x: corner[0], y: corner[1], width: box[0], height: box[1] })) seen.add(id);
    const { data } = await page.send("Page.captureScreenshot", { format: "jpeg", quality: 94, clip: { x: corner[0], y: corner[1], width: box[0], height: box[1], scale: 1 } });
    frames.push([data, at[0] - corner[0], at[1] - corner[1], held]);
  };
  const wait = async (ms) => { for (let n = Math.round(ms / 1000 * FPS); n > 0; n--) await frame(); };
  const point = async (to) => {
    const p = await page.js(`${RECT}(${JSON.stringify(to)})`);
    if (!p) throw new Error(`nothing on screen matches ${JSON.stringify(to)}`);
    return p;
  };
  // eased, with a slight bow like a hand moving a mouse, about as fast as a person does it
  const glide = async (to, ms) => {
    const [x0, y0] = at, [x1, y1] = to, d = Math.hypot(x1 - x0, y1 - y0);
    if (d < 1) return;
    const n = Math.round((ms ?? Math.min(800, Math.max(330, 260 + d * 0.55))) / 1000 * FPS);
    const nx = -(y1 - y0) / d, ny = (x1 - x0) / d, bow = Math.min(50, d * 0.07);
    for (let i = 1; i <= n; i++) {
      const t = i / n, e = t < .5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2, b = Math.sin(Math.PI * e) * bow;
      at = [x0 + (x1 - x0) * e + nx * b, y0 + (y1 - y0) * e + ny * b];
      await mouse("mouseMoved");
      await frame();
    }
  };
  const down = async () => { held = true; await mouse("mousePressed", { clickCount: 1 }); };
  const release = async () => { held = false; await mouse("mouseReleased", { button: "left", clickCount: 1 }); };
  return {
    wait,
    js: page.js,
    /** Waits for the app to get there. However long it takes, the clip shows it in `seconds` at most. */
    async watch(cond, seconds) {
      const from = frames.length;
      while (!await page.js(`!!(${cond})`)) { if (frames.length - from > FPS * 15) throw new Error("it never got to " + cond); await frame(); }
      const long = frames.splice(from), n = Math.min(long.length, Math.round(seconds * FPS));
      for (let i = 0; i < n; i++) frames.push(long[Math.floor(i * long.length / n)]);
    },
    async move(to, ms) { await glide(await point(to), ms); },
    async nudge(dx, dy) { await glide([at[0] + dx, at[1] + dy]); },
    async click(to) { await glide(await point(to)); await wait(140); await down(); await wait(110); await release(); },
    async press(to) { await glide(await point(to)); await wait(140); await down(); await wait(160); },
    release,
    place: () => mouse("mouseMoved"),
    home: () => glide([corner[0] + clip.from[0], corner[1] + clip.from[1]]),
  };
}

// ── the video ──

/** Runs in the page: draws each frame with the pointer on it (`scale` pixels per page pixel), fades the end into the start,
 *  and encodes them. Gives the encoded samples and the decoder's settings, as base64. */
const ENCODE = `async (frames, scale, out, fade, fps, bitrate) => {
  const canvas = new OffscreenCanvas(out[0], out[1]), ctx = canvas.getContext("2d"), ARROW = new Path2D("M2 2v21.5l5.6-5.1 3.7 8.7 4-1.7-3.7-8.5h7.9z");
  const picture = async (i) => createImageBitmap(await (await fetch("data:image/jpeg;base64," + frames[i][0])).blob());
  const b64 = (bytes) => { let s = ""; for (let i = 0; i < bytes.length; i += 32768) s += String.fromCharCode(...bytes.subarray(i, i + 32768)); return btoa(s); };
  const samples = []; let config = null, failed = null;
  const enc = new VideoEncoder({
    output: (chunk, meta) => { if (meta?.decoderConfig?.description) config ??= b64(new Uint8Array(meta.decoderConfig.description)); const d = new Uint8Array(chunk.byteLength); chunk.copyTo(d); samples.push([b64(d), chunk.type === "key"]); },
    error: (e) => { failed = e; },
  });
  const settings = { codec: "avc1.640028", width: out[0], height: out[1], framerate: fps, bitrate, bitrateMode: "variable", latencyMode: "quality", hardwareAcceleration: "prefer-software", avc: { format: "avc" } };
  if (!(await VideoEncoder.isConfigSupported(settings)).supported) throw new Error("this Chrome has no H.264 encoder for " + out.join("x"));
  enc.configure(settings);
  let pressed = -99;
  const pointer = (n) => {
    const [, x, y, down] = frames[n], ring = (n - pressed) / fps / .42;
    ctx.save(); ctx.scale(scale, scale); ctx.translate(x - 2, y - 2);
    if (ring < 1) { ctx.globalAlpha = .9 * (1 - ring); ctx.lineWidth = 2; ctx.strokeStyle = "#fff"; ctx.shadowColor = "rgba(0,0,0,.6)"; ctx.shadowBlur = 3; ctx.beginPath(); ctx.arc(2, 2, 6 + 16 * (1 - (1 - ring) ** 2), 0, 7); ctx.stroke(); }
    ctx.globalAlpha = 1; if (down) { ctx.translate(2, 2); ctx.scale(.86, .86); ctx.translate(-2, -2); }
    ctx.shadowColor = "rgba(0,0,0,.45)"; ctx.shadowBlur = 3 * scale; ctx.shadowOffsetY = scale;
    ctx.fillStyle = "#fff"; ctx.fill(ARROW); ctx.shadowColor = "transparent";
    ctx.strokeStyle = "#16171a"; ctx.lineWidth = 1.7; ctx.lineJoin = "round"; ctx.stroke(ARROW);
    ctx.restore();
  };
  const first = await picture(0);
  for (let n = 0; n < frames.length; n++) {
    const pic = await picture(n), left = (frames.length - 1 - n) / fps;
    ctx.drawImage(pic, 0, 0, out[0], out[1]); pic.close();
    if (frames[n][3] && !frames[n - 1]?.[3]) pressed = n;
    pointer(n);
    if (left < fade) { ctx.globalAlpha = 1 - left / fade; ctx.drawImage(first, 0, 0, out[0], out[1]); ctx.globalAlpha = 1; }
    const f = new VideoFrame(canvas, { timestamp: Math.round(n / fps * 1e6), duration: Math.round(1e6 / fps) });
    enc.encode(f, { keyFrame: n === 0 });
    f.close();
    while (enc.encodeQueueSize > 4) await new Promise((r) => { const c = new MessageChannel(); c.port1.onmessage = r; c.port2.postMessage(0); });
    if (failed) throw failed;
  }
  await enc.flush();
  return { samples, config };
}`;

/** An MP4 with one H.264 track, its index in front so it starts before it's fully loaded. */
function writeMp4(samples, config, [w, h]) {
  const u32 = (...n) => { const b = Buffer.alloc(n.length * 4); n.forEach((x, i) => b.writeUInt32BE(x >>> 0, i * 4)); return b; };
  const u16 = (...n) => { const b = Buffer.alloc(n.length * 2); n.forEach((x, i) => b.writeUInt16BE(x, i * 2)); return b; };
  const box = (type, ...parts) => { const body = Buffer.concat(parts); return Buffer.concat([u32(body.length + 8), Buffer.from(type, "latin1"), body]); };
  const MATRIX = u32(0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x40000000), TICK = 1000, RATE = 90000, STEP = RATE / FPS;
  const data = samples.map(([d]) => Buffer.from(d, "base64")), keys = samples.flatMap(([, key], i) => (key ? [i + 1] : []));
  const long = Math.round((samples.length / FPS) * TICK);
  const ftyp = box("ftyp", Buffer.from("isom"), u32(512), Buffer.from("isomiso2avc1mp41"));
  const avc1 = box("avc1", u32(0), u16(0, 1), u32(0, 0, 0, 0), u16(w, h), u32(0x480000, 0x480000, 0), u16(1), Buffer.alloc(32), u16(24, 0xffff), box("avcC", Buffer.from(config, "base64")),
    // the colours are sRGB's, in the range video uses
    box("colr", Buffer.from("nclx"), u16(1, 13, 1), Buffer.from([0])));
  const moov = (offset) => box("moov",
    box("mvhd", u32(0, 0, 0, TICK, long, 0x10000), u16(0x100, 0), u32(0, 0), MATRIX, Buffer.alloc(24), u32(2)),
    box("trak",
      box("tkhd", u32(3, 0, 0, 1, 0, long, 0, 0), u16(0, 0, 0, 0), MATRIX, u32(w * 65536, h * 65536)),
      box("mdia",
        box("mdhd", u32(0, 0, 0, RATE, samples.length * STEP), u16(0x55c4, 0)),
        box("hdlr", u32(0, 0), Buffer.from("vide"), Buffer.alloc(12), Buffer.from("video\0")),
        box("minf",
          box("vmhd", u32(1), Buffer.alloc(8)),
          box("dinf", box("dref", u32(0, 1), box("url ", u32(1)))),
          box("stbl",
            box("stsd", u32(0, 1), avc1),
            box("stts", u32(0, 1, samples.length, STEP)),
            box("stss", u32(0, keys.length, ...keys)),
            box("stsc", u32(0, 1, 1, samples.length, 1)),
            box("stsz", u32(0, 0, samples.length, ...data.map((d) => d.length))),
            box("stco", u32(0, 1, offset)))))));
  return Buffer.concat([ftyp, moov(ftyp.length + moov(0).length + 8), box("mdat", ...data)]);
}

/** Frames laid out in a grid, for looking through a clip. */
const SHEET = `async (frames, n) => {
  const pics = await Promise.all(Array.from({ length: n }, async (_, i) => createImageBitmap(await (await fetch("data:image/jpeg;base64," + frames[Math.floor(i * (frames.length - 1) / (n - 1))][0])).blob())));
  const w = 420, h = Math.round(w * pics[0].height / pics[0].width), cols = 5, canvas = new OffscreenCanvas(cols * w, Math.ceil(n / cols) * h), ctx = canvas.getContext("2d");
  pics.forEach((p, i) => ctx.drawImage(p, (i % cols) * w, Math.floor(i / cols) * h, w, h));
  const bytes = new Uint8Array(await (await canvas.convertToBlob({ type: "image/jpeg", quality: .85 })).arrayBuffer());
  let s = ""; for (let i = 0; i < bytes.length; i += 32768) s += String.fromCharCode(...bytes.subarray(i, i + 32768)); return btoa(s);
}`;

mkdirSync(OUT, { recursive: true });
if (SHEETS) mkdirSync(SHEETS, { recursive: true });
const page = await launch(), failed = [], shows = {};
await page.send("Page.addScriptToEvaluateOnNewDocument", { source: CLOCK });
try {
  for (const clip of CLIPS) for (const shot of CROPS.filter((c) => c.name === clip.name)) for (const id of [...shot.games, ...(shot.games.includes("zzz") ? ["default"] : [])].filter((g) => wanted(clip.name, g))) {
    const name = `${clip.name}-${id}`;
    try {
      // gachamod's own theme, on ZZZ
      const game = id === "default" ? "zzz" : id;
      await openApp(page, game, { size: sizeOf(shot, id), scale: SCALE, overlay: shot.overlay, theme: id === "default" ? id : undefined });
      if (shot.set) await page.js(shot.set(game));
      if (shot.go) { await page.js(js.go(shot.go)); await settle(page); }
      if (shot.after) { page.held = await shot.after(page, game); if (!shot.held) await settle(page); }
      const corner = await page.js(`(() => ${shot.crop})()`), frames = [], seen = new Set();
      const c = steps(page, clip, corner, shot.box, frames, seen);
      await clip.prep?.(c, page);
      await settle(page);
      await page.js("document.activeElement?.blur?.()");
      await c.place();
      await sleep(900);
      await page.js("__clock.stop()");
      await clip.run(c, game);
      await c.home();
      await c.wait(FADE * 1000);

      const out = shot.box.map((n) => 2 * Math.round(n * SCALE / 2));
      await page.js("window.__frames = []; true");
      for (let i = 0; i < frames.length; i += 12) await page.js(`window.__frames.push(...${JSON.stringify(frames.slice(i, i + 12))}); true`);
      const { samples, config } = await page.js(`(${ENCODE})(window.__frames, ${SCALE}, ${JSON.stringify(out)}, ${FADE}, ${FPS}, 1100000)`);
      const mp4 = writeMp4(samples, config, out);
      writeFileSync(join(OUT, `${name}.mp4`), mp4);
      shows[`site/src/clips/${name}.mp4`] = [...seen];
      keep(shows); // after each one, so a run that is cut off leaves the list right
      if (SHEETS) writeFileSync(join(SHEETS, `${name}.jpg`), Buffer.from(await page.js(`(${SHEET})(window.__frames, 15)`), "base64"));
      console.log(`${name}.mp4  ${out.join("x")}, ${(samples.length / FPS).toFixed(1)} s, ${Math.round(mp4.length / 1024)} KB`);
    } catch (e) {
      failed.push(`${name}: ${e.message.split("\n")[0]}`);
      console.log(failed.at(-1));
    }
  }
} finally { await page.close(); }
if (failed.length) { console.log(`\nnot recorded:\n  ${failed.join("\n  ")}`); process.exitCode = 1; }
