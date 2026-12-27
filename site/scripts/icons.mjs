// The site's icons: each game's app icon for the picker (from the App Store, the same source the app's game badges use,
// src/ui/GameBadge.tsx) and the page's own favicons from favicon.svg. Chrome does the resizing.
//
//   node site/scripts/icons.mjs
//
// Writes src/icons/<game>.webp (112 px), public/favicon.ico (32 px) and public/apple-touch-icon.png (180 px).
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { SITE, launch } from "./demo.mjs";

// the App Store ids from src/lib/games.ts, for the games with a look (src/games.ts)
const GAMES = { gi: 1517783697, hsr: 1599719154, zzz: 1606356401, ww: 6475033368, ef: 6752642477, nte: 6754593077, sp: 6758292278 };

const page = await launch();
/** A picture (as a data address) drawn `size` px square on `ground`, `inset` px in from the edge, as base64. */
const draw = (src, size, type, ground = "", inset = 0) => page.js(`(async () => {
  const img = new Image(); img.src = ${JSON.stringify(src)}; await img.decode();
  const c = Object.assign(document.createElement("canvas"), { width: ${size}, height: ${size} }), x = c.getContext("2d");
  x.imageSmoothingQuality = "high";
  if (${JSON.stringify(ground)}) { x.fillStyle = ${JSON.stringify(ground)}; x.fillRect(0, 0, ${size}, ${size}); }
  const room = ${size - inset * 2}, k = Math.min(room / img.naturalWidth, room / img.naturalHeight), w = img.naturalWidth * k, h = img.naturalHeight * k;
  x.drawImage(img, (${size} - w) / 2, (${size} - h) / 2, w, h);
  return c.toDataURL(${JSON.stringify(type)}, .86).split(",")[1];
})()`);
try {
  for (const [id, app] of Object.entries(GAMES)) {
    const found = (await (await fetch(`https://itunes.apple.com/lookup?id=${app}`)).json()).results?.[0]
      ?? (await (await fetch(`https://itunes.apple.com/lookup?id=${app}&country=jp`)).json()).results?.[0];
    const art = Buffer.from(await (await fetch(found.artworkUrl512)).arrayBuffer());
    const webp = Buffer.from(await draw(`data:image/jpeg;base64,${art.toString("base64")}`, 112, "image/webp"), "base64");
    writeFileSync(join(SITE, "src/icons", `${id}.webp`), webp);
    console.log(`${id}.webp  ${webp.length} bytes`);
  }
  const svg = `data:image/svg+xml;base64,${readFileSync(join(SITE, "public/favicon.svg")).toString("base64")}`;
  writeFileSync(join(SITE, "public/apple-touch-icon.png"), Buffer.from(await draw(svg, 180, "image/png", "#0d0b0c", 26), "base64"));
  // an .ico holding one 32 px PNG
  const png = Buffer.from(await draw(svg, 32, "image/png"), "base64"), head = Buffer.alloc(22);
  head.writeUInt16LE(1, 2); head.writeUInt16LE(1, 4); head[6] = 32; head[7] = 32; head.writeUInt16LE(1, 10); head.writeUInt16LE(32, 12);
  head.writeUInt32LE(png.length, 14); head.writeUInt32LE(22, 18);
  writeFileSync(join(SITE, "public/favicon.ico"), Buffer.concat([head, png]));
  console.log("favicon.ico and apple-touch-icon.png");
} finally { await page.close(); }
