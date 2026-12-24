// The day's pick, the same on both pages: it comes from the date, the character and how often "Pick again" was pressed
// today, which is kept in the extension's storage.
const $ = (id) => document.getElementById(id);
const today = () => new Date().toLocaleDateString("sv");

function numberFrom(text) {
  let h = 2166136261;
  for (const c of text) h = Math.imul(h ^ c.codePointAt(0), 16777619);
  return h >>> 0;
}

/** How often each character was picked again today: { "zzz:Belle": 2 }, and "zzz:" for everyone. */
async function rolls() {
  const kept = await gachamod.storage.get("rolls");
  return kept && kept.day === today() ? kept.counts : {};
}

async function rollAgain(key) {
  const counts = await rolls();
  counts[key] = (counts[key] || 0) + 1;
  await gachamod.storage.set("rolls", { day: today(), counts });
}

/** The skin for one character. Sub-mods go with their skin, so they aren't picked by themselves. */
function pickFor(game, character, mods, counts) {
  const skins = mods.filter((m) => m.character === character && !m.parent).sort((a, b) => a.id.localeCompare(b.id));
  if (!skins.length) return null;
  const start = numberFrom(`${today()} ${game} ${character} ${counts[`${game}:`] || 0}`);
  return skins[(start + (counts[`${game}:${character}`] || 0)) % skins.length];
}
