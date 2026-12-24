// The page side of gachamod's extension API (docs/extensions.md). gachamod writes this script first into every
// extension page, so `window.gachamod` is there before the page's own scripts run. The page runs in a sandboxed
// frame: it talks to the app only through these messages, and the app checks each call against the package's
// permissions. It also gives the page the app's colours as CSS variables (--bg, --text, --accent ...), reports the
// page's height so the frame fits it, tells the app about the page's script errors, and lets a game controller and the
// app's shortcuts reach into the page.
//
// The page and the app talk over a message port. The app takes it only with the key this copy was served with, which
// works once, so another site shown in this frame can't take the page's place (gacha-core extensions.rs new_page_key).
// Owner: EXTENSIONS area. Plain JavaScript on purpose: the Rust side serves this exact file, with the key filled in.
(() => {
  "use strict";
  if (window.gachamod) return;
  const KEY = "__GACHAMOD_PAGE_KEY__";
  const channel = new MessageChannel();
  const port = channel.port1;
  const pending = new Map();
  const handlers = new Map();
  let seq = 0;
  let context = null;
  let markReady;
  const ready = new Promise((r) => { markReady = r; });
  const post = (msg) => port.postMessage(msg);

  function call(method, params) {
    return new Promise((resolve, reject) => {
      const id = ++seq;
      pending.set(id, { resolve, reject });
      post({ type: "call", id, method, params: params === undefined ? null : params });
    });
  }
  function emit(name, data) {
    for (const f of handlers.get(name) || []) { try { f(data); } catch (e) { console.error(e); } }
  }

  // plain defaults in the app's colours; :where() keeps them easy to override
  const base = document.createElement("style");
  base.textContent = ":where(html){color-scheme:dark light}"
    + ":where(body){margin:0;padding:0;background:transparent;color:var(--text);font:14px/1.5 var(--font,system-ui,sans-serif)}"
    + ":where(a){color:var(--accent-ink)}:where(button,input,select,textarea){font:inherit;color:inherit}"
    + ":where(:focus-visible){outline:2px solid var(--ring);outline-offset:2px}"
    // the app's scrollbars (src/styles/base.css)
    + "::-webkit-scrollbar{width:10px;height:10px}::-webkit-scrollbar-button{display:none}::-webkit-scrollbar-track,::-webkit-scrollbar-corner{background:transparent}"
    + "::-webkit-scrollbar-thumb{min-height:40px;min-width:40px;border:3px solid transparent;border-radius:10px;background:var(--scroll,color-mix(in srgb,var(--text) 24%,transparent)) padding-box}"
    + "::-webkit-scrollbar-thumb:hover{border-width:1px;background-color:var(--scroll-on,color-mix(in srgb,var(--text) 46%,transparent))}";
  (document.head || document.documentElement).prepend(base);

  function applyTheme(t) {
    if (!t) return;
    const r = document.documentElement;
    for (const k of Object.keys(t.vars || {})) r.style.setProperty(k, t.vars[k]);
    r.dataset.scheme = t.scheme;
    r.style.colorScheme = t.scheme;
  }

  port.onmessage = (e) => {
    const m = e.data;
    if (!m) return;
    if (m.type === "reply") {
      const p = pending.get(m.id);
      if (!p) return;
      pending.delete(m.id);
      if (m.error) p.reject(new Error(m.error)); else p.resolve(m.result);
    } else if (m.type === "context") {
      context = m.context;
      applyTheme(m.theme);
      markReady(context);
      emit("context", context);
    } else if (m.type === "mods") {
      emit("mods");
    } else if (m.type === "theme") {
      applyTheme(m.theme);
      emit("theme", m.theme);
    } else if (m.type === "pad") {
      pad(m);
    }
  };

  // what goes wrong in the page: the app shows it to whoever is making the package
  let told = 0;
  const problem = (text, where) => { if (text && told++ < 20) post({ type: "problem", text: String(text).slice(0, 500), where: where || "" }); };
  const file = (url) => String(url || "").split(/[?#]/)[0].split("/").slice(-1)[0];
  window.addEventListener("error", (e) => {
    const el = e.target;
    if (el && el !== window && el.tagName) problem(`${el.tagName.toLowerCase()} couldn't load ${file(el.src || el.href)}`);
    else problem(e.message, e.lineno ? `${file(e.filename)}:${e.lineno}` : "");
  }, true);
  window.addEventListener("unhandledrejection", (e) => {
    const r = e.reason;
    const at = r && r.stack && /([\w.-]+\.js)[^:\s]*:(\d+)/.exec(r.stack);
    problem((r && r.message) || r, at && at[1] ? `${at[1]}:${at[2]}` : "");
  });
  window.addEventListener("securitypolicyviolation", (e) => {
    problem(`The page's rules blocked ${e.blockedURI || "something"} (${e.violatedDirective})`, e.lineNumber ? `${file(e.sourceFile)}:${e.lineNumber}` : "");
  });
  // the frame has no dialogs: a confirm() that quietly says no would be a riddle
  for (const name of ["alert", "confirm", "prompt"]) {
    window[name] = () => { throw new Error(`${name}() doesn't work in an extension. Draw it in the page`); };
  }

  // the frame takes the page's height
  let lastHeight = 0;
  const report = () => {
    const h = Math.ceil(Math.max(document.documentElement.scrollHeight, document.body ? document.body.scrollHeight : 0));
    if (h !== lastHeight) { lastHeight = h; post({ type: "size", height: h }); }
  };
  new ResizeObserver(report).observe(document.documentElement);
  window.addEventListener("load", report);

  // the app's shortcuts (Back, search, Ctrl+1 ...) still work while the page has focus, unless the page used the key
  window.addEventListener("keydown", (e) => {
    if (e.defaultPrevented) return;
    const t = e.target;
    const typing = t && (/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) || t.isContentEditable);
    const fkey = /^F\d+$/.test(e.key);
    if (!(e.ctrlKey || e.altKey || e.metaKey || e.key === "Escape" || fkey)) return;
    if (typing && (e.ctrlKey || e.metaKey) && !e.altKey && /^[acvxyz]$/i.test(e.key)) return;
    post({ type: "key", key: e.key, code: e.code, ctrl: e.ctrlKey, alt: e.altKey, shift: e.shiftKey, meta: e.metaKey });
  });

  // a game controller moves between the page's buttons; past the last one it hands focus back to the app
  const FOCUSABLE = 'button:not([disabled]), a[href], input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
  function visible(el) {
    const r = el.getBoundingClientRect();
    return r.width > 2 && r.height > 2 && getComputedStyle(el).visibility !== "hidden";
  }
  function pad(m) {
    const cur = document.activeElement;
    if (m.press) {
      if (cur && cur !== document.body) cur.click();
      return;
    }
    const list = Array.from(document.querySelectorAll(FOCUSABLE)).filter(visible);
    const dx = m.dx || 0, dy = m.dy || 0;
    if (m.enter || !cur || cur === document.body || !list.includes(cur)) {
      const first = dy < 0 || dx < 0 ? list[list.length - 1] : list[0];
      if (first) { first.focus(); first.scrollIntoView({ block: "nearest" }); } else post({ type: "leave", dx, dy });
      return;
    }
    const a = cur.getBoundingClientRect(), ax = a.left + a.width / 2, ay = a.top + a.height / 2;
    let best = null, score = Infinity;
    for (const el of list) {
      if (el === cur) continue;
      const b = el.getBoundingClientRect(), bx = b.left + b.width / 2, by = b.top + b.height / 2;
      const along = dx ? (bx - ax) * dx : (by - ay) * dy;
      if (along <= 4) continue;
      const s = along + (dx ? Math.abs(by - ay) : Math.abs(bx - ax)) * 2.2;
      if (s < score) { score = s; best = el; }
    }
    if (best) { best.focus(); best.scrollIntoView({ block: "nearest" }); } else post({ type: "leave", dx, dy });
  }

  const wrapResponse = (r) => Object.assign({}, r, {
    ok: r.status >= 200 && r.status < 300,
    text: () => r.body,
    json: () => JSON.parse(r.body),
  });

  window.gachamod = {
    version: 1,
    /** Where the page is shown: { extension, slot, game, character }. */
    get context() { return context; },
    /** Resolves with the context once the app has sent it. */
    ready,
    /** "context" (game or character changed), "mods" (the library changed) or "theme". Returns a function that stops
     *  listening. */
    on(name, f) {
      const list = handlers.get(name) || [];
      list.push(f);
      handlers.set(name, list);
      return () => handlers.set(name, (handlers.get(name) || []).filter((x) => x !== f));
    },
    call,
    // changes, each with a permission of its own in permissions.manage and only right after a click or a key press
    setMods: (ids, on) => call("setMods", { ids: Array.isArray(ids) ? ids : [ids], on: on === undefined || !!on }),
    options: (modId) => call("options", { modId }),
    setOption: (modId, option, value) => call("setOption", { modId, option, value }),
    setOptions: (modId, values) => call("setOptions", { modId, values }),
    profiles: () => call("profiles"),
    useProfile: (id) => call("useProfile", { id }),
    saveProfile: (name) => call("saveProfile", { name }),
    install: (what) => call("install", what),
    /** Closes the panel a menu entry opened. */
    close: () => call("close"),
    game: () => call("game"),
    characters: () => call("characters"),
    mods: (filter) => call("mods", filter || null),
    player: () => call("player"),
    fetch: (url, init) => call("fetch", { url: String(url), method: init && init.method, headers: (init && init.headers) || {}, body: init && init.body }).then(wrapResponse),
    readFile: (path) => call("readFile", { path }),
    readJson: (path) => call("readFile", { path }).then((t) => JSON.parse(t)),
    listDir: (path) => call("listDir", { path }),
    apps: () => call("apps"),
    openApp: (name) => call("openApp", { name }),
    openUrl: (url) => call("openUrl", { url: String(url) }),
    go: (route) => call("go", route),
    toast: (text, bad) => call("toast", { text: String(text), bad: !!bad }),
    storage: {
      get: (key) => call("storage.get", { key }),
      set: (key, value) => call("storage.set", { key, value }),
      remove: (key) => call("storage.set", { key, value: null }),
      all: () => call("storage.all"),
    },
  };
  window.parent.postMessage({ gachamod: 1, type: "ready", key: KEY }, "*", [channel.port2]);
})();
