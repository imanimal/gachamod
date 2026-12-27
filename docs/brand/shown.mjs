// What a picture shows of GameBanana: the mods, tools and creators that can be seen in it. The store pictures, the
// README's and the website's are full of other people's work, and all of it gets credit (credits.mjs). So the scripts
// that take them ask the page at that moment what is on screen, by the address of its picture or by its name, and keep
// the answer in shown.json next to the pictures: capture.mjs and render.mjs here, pictures.mjs and clips.mjs in
// site/scripts. Not run on its own.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
/** The folders with a shown.json. The one in docs/brand has the pictures for everywhere: the README's banner, out/ and
 *  the link preview (site/public/og.png). */
const FOLDERS = ["docs/gamebanana/pictures", "docs/caimogu/pictures", "docs/brand", "site/src/shots", "site/src/clips"];
const folderOf = (picture) => FOLDERS.find((f) => picture.startsWith(`${f}/`)) ?? "docs/brand";

/** Runs in the page, before the app. It learns whose each picture and name is from the picked mods, from everything
 *  GameBanana answers and from the library the scripts put in (`library`), and says what is in view (`look`). */
function inPage(kept) {
  const pics = new Map(), names = new Map(), people = new Map();
  const file = (url) => url.split(/[?#]/)[0].split("/").pop().replace(/^\d+-\d+_/, "");
  const word = (s) => String(s ?? "").normalize("NFKC").replace(/\s+/g, " ").trim().toLowerCase();
  const put = (map, key, id) => { if (key) map.set(key, (map.get(key) ?? new Set()).add(id)); };
  const learn = (o) => {
    if (!o || typeof o !== "object") return;
    const [, kind, row] = /gamebanana\.com\/(\w+)\/(\d+)$/.exec(o._sProfileUrl ?? "") ?? [], id = `${kind}/${row}`;
    if (kind === "members") {
      put(people, word(o._sName), id);
      // everyone without a picture of their own has the same one, under /static/
      for (const k of ["_sAvatarUrl", "_sHdAvatarUrl", "_sHovatarUrl", "_sHdHovatarUrl", "_sUpicUrl"]) if (/\/img\//.test(o[k] ?? "")) put(pics, file(o[k]), id);
    } else if (kind && kind !== "games" && o._aPreviewMedia) {
      put(names, word(o._sName), id);
      for (const i of o._aPreviewMedia._aImages ?? []) put(pics, file(i._sFile), id);
    }
    for (const v of Object.values(o)) learn(v);
  };
  learn(kept);
  const real = window.fetch.bind(window);
  window.fetch = async (input, init) => {
    const answer = await real(input, init);
    if (/^https:\/\/gamebanana\.com\/apiv/.test(String(input?.url ?? input))) answer.clone().json().then(learn, () => {});
    return answer;
  };
  const library = (mods) => {
    for (const m of mods) if (m.source?.modId) {
      put(names, word(m.name), `mods/${m.source.modId}`);
      if (m.preview) put(pics, file(m.preview), `mods/${m.source.modId}`);
    }
  };

  const look = (clip) => {
    const view = clip ?? { x: 0, y: 0, width: innerWidth, height: innerHeight }, found = new Map();
    // what lets the mouse through would be missed by elementsFromPoint
    const reach = document.head.appendChild(Object.assign(document.createElement("style"), { textContent: "*, *::before, *::after { pointer-events: auto !important }" }));
    const styles = new Map(), style = (e) => { let s = styles.get(e); if (!s) styles.set(e, s = getComputedStyle(e)); return s; };
    // a panel that lets next to nothing through (the details of a mod do, blurred) hides what's behind it
    const COLOR = /(?:rgba?|color|oklab|oklch|lab)\([^)]*\)/g, thick = (c) => Number(/(?:\/|^rgba\((?:[^,]+,){3})\s*([\d.]+)\)$/.exec(c)?.[1] ?? 1) >= .85;
    const solid = (e) => {
      const s = style(e);
      if (Number(s.opacity) < .85) return false;
      return thick(s.backgroundColor) || s.backgroundImage.split(/,\s*(?=(?:repeating-)?(?:linear|radial|conic)-gradient\(|url\()/).some((layer) => { const colors = layer.startsWith("linear") ? layer.match(COLOR) : null; return !!colors && colors.every(thick); });
    };
    /** The part of `r` that can be seen: inside the view and every box that cuts it off, and not all behind something. */
    const seen = (e, r) => {
      let l = Math.max(r.left, view.x), t = Math.max(r.top, view.y), right = Math.min(r.right, view.x + view.width), b = Math.min(r.bottom, view.y + view.height);
      let place = style(e).position;
      for (let p = e.parentElement; p && place !== "fixed" && right > l && b > t; p = p.parentElement) {
        const s = style(p);
        if (place === "absolute" && s.position === "static" && s.transform === "none" && s.filter === "none" && s.contain === "none") continue;
        const q = p.getBoundingClientRect();
        if (s.overflowX !== "visible") { l = Math.max(l, q.left); right = Math.min(right, q.right); }
        if (s.overflowY !== "visible") { t = Math.max(t, q.top); b = Math.min(b, q.bottom); }
        place = s.position;
      }
      if (right - l < 1 || b - t < 1 || !e.checkVisibility({ opacityProperty: true, visibilityProperty: true, contentVisibilityAuto: true })) return null;
      // asked on a grid of 8 by 8: the part from the first to the last place nothing covers
      const wide = (right - l) / 8, high = (b - t) / 8, free = [];
      for (let i = 0; i < 8; i++) for (let j = 0; j < 8; j++) {
        for (const over of document.elementsFromPoint(l + (i + .5) * wide, t + (j + .5) * high)) {
          if (over === e || over.contains(e)) { free.push([i, j]); break; }
          if (!e.contains(over) && solid(over)) break;
        }
      }
      if (!free.length) return null;
      const [x0, x1] = [Math.min, Math.max].map((f) => f(...free.map((p) => p[0]))), [y0, y1] = [Math.min, Math.max].map((f) => f(...free.map((p) => p[1])));
      return [l + x0 * wide, t + y0 * high, (x1 - x0 + 1) * wide, (y1 - y0 + 1) * high].map(Math.round);
    };
    const add = (ids, by, e, rects) => { for (const r of rects) { const box = seen(e, r); if (box) for (const id of ids) found.set(`${id} ${by} ${box}`, { id, by, box }); } };

    for (const e of document.querySelectorAll("body, body *")) {
      const r = e.getBoundingClientRect();
      if (e !== document.body && (r.width < 1 || r.height < 1 || r.right <= view.x || r.bottom <= view.y || r.left >= view.x + view.width || r.top >= view.y + view.height)) continue;
      const urls = [e.localName === "img" && e.naturalWidth ? e.currentSrc || e.src : ""];
      for (const s of [style(e), getComputedStyle(e, "::before"), getComputedStyle(e, "::after")]) for (const p of [s.backgroundImage, s.content, s.borderImageSource]) if (p.includes("url(")) urls.push(...[...p.matchAll(/url\("([^"]+)"\)/g)].map((m) => m[1]));
      for (const url of urls) {
        if (!/^https:\/\/images\.gamebanana\.com\/img\/(ss|av|upic)\//.test(url)) continue;
        // one nobody told us about keeps its address: credits.mjs stops at it
        add(pics.get(file(url)) ?? [url], "picture", e, [r]);
      }
    }
    const text = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n; (n = text.nextNode());) {
      const t = word(n.data), e = n.parentElement;
      // a character can have the same name as a mod, and #others lists other mod managers, which aren't mods
      if (t.length < 2 || e.closest("script, style, .qlink-char, .qlink-cat, .ov-who-n, .ov-hero h1, .roster-tile, #others")) continue;
      const said = (name, ids) => {
        // only the name's own letters have to be in view, not the sentence it's in
        const range = document.createRange(), from = n.data.toLowerCase().indexOf(name);
        range.selectNodeContents(n);
        if (from >= 0) { range.setStart(n, from); range.setEnd(n, from + name.length); }
        add(ids, "name", e, range.getClientRects());
      };
      for (const [name, ids] of names) if (t === name || (name.length > 7 && name.includes(" ") && t.includes(name))) said(name, ids);
      for (const [name, ids] of people) if (t === name || t.endsWith(` ${name}`) || (name.length > 5 && t.includes(name))) said(name, ids);
    }
    reach.remove();
    return [...found.values()];
  };
  window.__shown = { library, look };
}

/** Page code to run before the app, for `look` to work. `kept`: the mods the page may show, as in mods.json. */
export const watching = (kept) => `(${inPage})(${JSON.stringify(kept)});\n`;

/** Everything of GameBanana's in view, or in `clip` ({ x, y, width, height } in page pixels): [{ id: "mods/565408" or
 *  "members/1630838", by: "picture" or "name", box: [left, top, width, height] }]. */
export const look = (page, clip) => page.js(`__shown.look(${JSON.stringify(clip ?? null)})`);

/** The ids of what `rows` leave in a picture. `place` gives a box's place on it, `area` is the part that shows it and
 *  `over` what lies on top, all [left, top, width, height]. */
export function left(rows, place, area, over = []) {
  const ids = new Set();
  for (const { id, box } of rows) {
    const [x, y, w, h] = place(box), l = Math.max(x, area[0]), t = Math.max(y, area[1]), r = Math.min(x + w, area[0] + area[2]), b = Math.min(y + h, area[1] + area[3]);
    if (r - l < 3 || b - t < 3) continue;
    const covered = (px, py) => over.some((o) => px > o[0] && py > o[1] && px < o[0] + o[2] && py < o[1] + o[3]);
    for (let py = t + 1; py < b && !ids.has(id); py += 3) for (let px = l + 1; px < r; px += 3) if (!covered(px, py)) { ids.add(id); break; }
  }
  return [...ids];
}

/** A mark of a picture's file, so one taken again without its list is noticed. */
export const markOf = (picture) => createHash("sha256").update(readFileSync(join(ROOT, picture))).digest("hex").slice(0, 12);
const read = (folder) => { const f = join(ROOT, folder, "shown.json"); return existsSync(f) ? JSON.parse(readFileSync(f, "utf8")) : {}; };

/** Every picture's list: { its path from the repo's root: { mark, shows: ids } }. */
export const listed = () => Object.assign({}, ...FOLDERS.map(read));

/** Writes what pictures show into the shown.json of their folder. `shows`: { path from the repo's root: ids }. Pictures
 *  that are gone leave it. */
export function keep(shows) {
  for (const folder of new Set(Object.keys(shows).map(folderOf))) {
    const all = read(folder);
    for (const [picture, ids] of Object.entries(shows)) if (folderOf(picture) === folder) all[picture] = { mark: markOf(picture), shows: [...new Set(ids)].sort() };
    const rows = Object.keys(all).filter((p) => existsSync(join(ROOT, p))).sort().map((p) => `  ${JSON.stringify(p)}: ${JSON.stringify(all[p])}`);
    writeFileSync(join(ROOT, folder, "shown.json"), `{\n${rows.join(",\n")}\n}\n`);
  }
}
