// Saves each game's app icon for the site, from the App Store (the same source the app's game badges use, src/ui/GameBadge.tsx).
//
//   node site/scripts/game-icons.mjs
//
// Looks up each game's App Store id, fetches its icon at 256 px and saves a WebP (through ffmpeg) to site/src/icons.
import { execFileSync } from "node:child_process";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const OUT = resolve(dirname(fileURLToPath(import.meta.url)), "../src/icons");
// the App Store ids from src/lib/games.ts
const GAMES = { gi: 1517783697, hsr: 1599719154, zzz: 1606356401, ww: 6475033368, hi3: 1336342304, ef: 6752642477, pgr: 1571685286, idv: 1347780764 };

mkdirSync(OUT, { recursive: true });
const failed = [];
for (const [id, app] of Object.entries(GAMES)) {
  try {
    const r = await fetch(`https://itunes.apple.com/lookup?id=${app}`);
    const url = (await r.json()).results?.[0]?.artworkUrl512;
    if (!url) throw new Error("no icon listed");
    const png = await fetch(url.replace(/\/[^/]+$/, "/256x256bb.png"));
    if (!png.ok) throw new Error(`icon download failed (${png.status})`);
    const tmp = join(tmpdir(), `gachamod-icon-${id}.png`);
    writeFileSync(tmp, Buffer.from(await png.arrayBuffer()));
    execFileSync("ffmpeg", ["-y", "-loglevel", "error", "-i", tmp, "-c:v", "libwebp", "-quality", "88", join(OUT, `${id}.webp`)]);
    rmSync(tmp);
    console.log(`${id}.webp`);
  } catch (e) {
    failed.push(`${id}: ${e.message}`);
  }
}
if (failed.length) { console.log(`\nfailed:\n  ${failed.join("\n  ")}`); process.exitCode = 1; }
