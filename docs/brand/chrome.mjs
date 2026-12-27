// Headless Chrome for the brand scripts (capture.mjs, render.mjs, mods.mjs): starts one hidden browser with its own
// profile in the temp folder and opens pages in it, each with its own storage, driven over the DevTools protocol.
// Not run on its own. Set CHROME to use another Chromium browser.
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Starts Chrome. `open()` gives a page, `close()` ends the browser and removes its profile. */
export async function launch() {
  const exe = [process.env.CHROME, "C:/Program Files/Google/Chrome/Application/chrome.exe",
    join(process.env.LOCALAPPDATA ?? "", "Google/Chrome/Application/chrome.exe"),
    "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"].find((p) => p && existsSync(p));
  if (!exe) throw new Error("Chrome isn't installed. Set CHROME to a Chromium browser");
  const profile = mkdtempSync(join(tmpdir(), "gm-brand-"));
  const child = spawn(exe, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`,
    // the graphics card only with GM_GPU=1: runs side by side on it have crashed the PC
    ...(process.env.GM_GPU === "1" ? ["--use-angle=d3d11", "--ignore-gpu-blocklist", "--enable-gpu-rasterization"] : ["--disable-gpu", "--enable-unsafe-swiftshader"]),
    // pages next to each other all keep drawing
    "--disable-backgrounding-occluded-windows", "--disable-renderer-backgrounding", "--disable-background-timer-throttling",
    "--hide-scrollbars", "--force-color-profile=srgb", "--no-first-run", "--no-default-browser-check", "--mute-audio", "about:blank",
  ], { stdio: ["ignore", "ignore", "pipe"] });
  process.once("exit", () => child.kill());
  const address = await new Promise((done, fail) => {
    let said = "";
    child.stderr.on("data", (d) => { said += d; const m = /ws:\/\/\S+/.exec(said); if (m) done(m[0]); });
    child.on("exit", () => fail(new Error("Chrome closed before it was ready")));
    setTimeout(() => fail(new Error("Chrome didn't start")), 30000).unref();
  });
  const ws = new WebSocket(address);
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  let last = 0;
  const waiting = new Map();
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    const w = m.id && waiting.get(m.id);
    if (!w) return;
    waiting.delete(m.id);
    if (m.error) w.fail(new Error(m.error.message)); else w.done(m.result);
  };
  const send = (method, params = {}, sessionId) => new Promise((done, fail) => {
    const id = ++last;
    waiting.set(id, { done, fail });
    ws.send(JSON.stringify({ id, method, params, sessionId }));
  });

  async function open() {
    const { browserContextId } = await send("Target.createBrowserContext");
    const { targetId } = await send("Target.createTarget", { url: "about:blank", browserContextId, newWindow: true });
    const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
    const page = {
      send: (method, params) => send(method, params, sessionId),
      size: (width, height, scale) => page.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile: false }),
      /** Runs code in the page and gives its value. Asked while the page is loading, it asks the new page. */
      async js(expression, tries = 30) {
        let r;
        try { r = await page.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true }); } catch (e) {
          if (tries > 0 && /navigated or closed|context/i.test(e.message)) { await sleep(300); return page.js(expression, tries - 1); }
          throw e;
        }
        if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
        return r.result.value;
      },
      /** Waits until `cond` (page code) is true, up to `ms`. */
      until: (cond, ms = 15000) => page.js(`new Promise((done) => { const t0 = Date.now(); const tick = () => { let ok = false; try { ok = !!(${cond}); } catch {} if (ok || Date.now() - t0 > ${ms}) done(ok); else setTimeout(tick, 120); }; tick(); })`),
      /** A picture of the page, or of `clip` ({ x, y, width, height } in page pixels). */
      async shot(options) {
        const { clip, ...rest } = options;
        const r = await page.send("Page.captureScreenshot", { ...rest, captureBeyondViewport: false, ...(clip ? { clip: { ...clip, scale: 1 } } : {}) });
        return Buffer.from(r.data, "base64");
      },
      close: () => send("Target.disposeBrowserContext", { browserContextId }),
    };
    await page.send("Page.enable");
    await page.send("Runtime.enable");
    return page;
  }

  return {
    open,
    async close() {
      const gone = new Promise((r) => child.once("exit", r));
      // the browser can go before it answers
      send("Browser.close").catch(() => {});
      await Promise.race([gone, sleep(4000)]);
      child.kill();
      ws.close();
      for (let i = 0; i < 5; i++) { try { rmSync(profile, { recursive: true, force: true }); break; } catch { await sleep(500); } }
    },
  };
}

/** Runs `work` over `list`, at most `n` at a time. */
export async function pool(list, n, work) {
  const left = [...list];
  await Promise.all(Array.from({ length: Math.min(n, left.length) }, async () => { while (left.length) await work(left.shift()); }));
}
