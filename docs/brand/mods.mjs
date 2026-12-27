// Picks which GameBanana mods the pictures show. Every mod in a picture has to be fully dressed, so nothing comes
// from GameBanana's live lists: capture.mjs shows only the mods kept in mods.json, chosen by eye with this script.
//
//   node docs/brand/mods.mjs sheet zzz [pages]     a numbered sheet of the game's most liked mods, to choose from
//   node docs/brand/mods.mjs keep zzz 575138 ...   save those mods' GameBanana records to mods.json, replacing the game's
//   node docs/brand/mods.mjs add zzz 575138 ...    the same, next to the ones there
//   node docs/brand/mods.mjs kept zzz              a sheet of the ones kept
//
// Sheets go to the temp folder and their paths are printed.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, sleep } from "./chrome.mjs";

const FILE = join(dirname(fileURLToPath(import.meta.url)), "mods.json");
const API = "https://gamebanana.com/apiv11";
/** GameBanana's game id and, where characters have their own category, that category's address part. */
const GAMES = { gi: 8552, hsr: 18366, zzz: 19567, ww: 20357, ef: 21842, hi3: 10349, pgr: 19942, p5x: 20149, gf2: 19494, idv: 19670, ss: 23629, sp: 24145, nte: 23012 };

const [what, game, ...rest] = process.argv.slice(2);
if (!["sheet", "keep", "add", "kept"].includes(what) || !GAMES[game]) {
  console.error("usage: node docs/brand/mods.mjs sheet|keep|add|kept <game> [pages or mod ids]");
  process.exit(1);
}
const kept = existsSync(FILE) ? JSON.parse(readFileSync(FILE, "utf8")) : {};
const get = async (url, tries = 5) => {
  try {
    const r = await fetch(url);
    if (!r.ok) throw new Error(`${r.status} from ${url}`);
    return await r.json();
  } catch (e) {
    if (tries <= 1) throw e;
    await sleep(2000);
    return get(url, tries - 1);
  }
};
const picture = (m) => { const i = m._aPreviewMedia?._aImages?.[0]; return i ? `${i._sBaseUrl}/${i._sFile530 ?? i._sFile}` : null; };

/** The game's most liked mods without a content rating that have a picture, kept in the temp folder for a day. */
async function liked(pages) {
  const file = join(tmpdir(), `gm-mods-${game}.json`);
  const old = existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : null;
  if (old && old.pages >= pages && Date.now() - old.at < 86400000) return old.list;
  const out = [];
  for (let p = 1; p <= pages; p++) {
    const r = await get(`${API}/Mod/Index?_nPage=${p}&_nPerpage=50&_sSort=Generic_MostLiked&_aFilters[Generic_Game]=${GAMES[game]}`);
    out.push(...r._aRecords.filter((m) => !m._bHasContentRatings && m._sInitialVisibility === "show" && picture(m)));
    if (r._aMetadata._bIsComplete) break;
  }
  writeFileSync(file, JSON.stringify({ at: Date.now(), pages, list: out }));
  return out;
}

async function sheet(list, name) {
  const browser = await launch();
  const page = await browser.open();
  const PER = 63;
  for (let n = 0; n * PER < list.length; n++) {
    const part = list.slice(n * PER, (n + 1) * PER);
    await page.size(1600, 1290, 1);
    const html = `<style>body{margin:8px;background:#222;color:#fff;font:11px/1.15 sans-serif;display:grid;grid-template-columns:repeat(9,1fr);grid-auto-rows:176px;gap:6px}figure{margin:0}img{width:100%;height:134px;object-fit:contain;background:#000;display:block}</style>${
      part.map((m) => `<figure><img src="${picture(m)}"><b>${m._idRow}</b> ${m._sName.replace(/</g, "").slice(0, 40)}<br>${(m._aSubCategory?._sName ?? m._aCategory?._sName ?? m._aRootCategory?._sName ?? "").slice(0, 26)}</figure>`).join("")}`;
    await page.js(`document.write(${JSON.stringify(html)}); document.close(); true`);
    await page.until("[...document.images].every((i) => i.complete)", 30000);
    const file = join(tmpdir(), `gm-mods-${game}-${name}-${n + 1}.jpg`);
    writeFileSync(file, await page.shot({ format: "jpeg", quality: 80 }));
    console.log(file);
  }
  await browser.close();
}

if (what === "sheet") await sheet(await liked(Number(rest[0]) || 20), "liked");
else if (what === "kept") await sheet(kept[game] ?? [], "kept");
else {
  const ids = rest.map(Number);
  const have = new Map([...(kept[game] ?? []), ...(await liked(20))].map((m) => [m._idRow, m]));
  const list = [...(what === "add" ? (kept[game] ?? []).map((m) => m._idRow).filter((id) => !ids.includes(id)) : []), ...ids].map((id) => {
    if (!have.has(id)) console.log(`  ${id} isn't among the most liked mods without a content rating`);
    return have.get(id);
  }).filter(Boolean);
  kept[game] = list;
  writeFileSync(FILE, `{\n${Object.entries(kept).map(([g, l]) => `${JSON.stringify(g)}: [\n${l.map((m) => JSON.stringify(m)).join(",\n")}\n]`).join(",\n")}\n}\n`);
  console.log(`${list.length} mods kept for ${game}`);
}
