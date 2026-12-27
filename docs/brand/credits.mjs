// Credit for everyone whose mod is in one of gachamod's pictures: the store pages, the README, the website and its clips.
// Which mods those are comes from the shown.json files the scripts that take the pictures write (shown.mjs); who made
// them from the mods' own pages on GameBanana, and from credits-more.json, the people a page only names in its text.
//
//   node docs/brand/credits.mjs            makes the lists again (a few calls to GameBanana)
//   node docs/brand/credits.mjs --check    writes nothing and fails when a picture shows a mod or a creator the lists
//                                          leave out. render.mjs runs it after each retake
//
// The lists: credits.json, credits.md (the same to read, linked in the README), credits-site.json (what the website's
// pictures show) and MODS in both posts.html, for the list at the end of each game's page.
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT, listed, markOf } from "./shown.mjs";

const CHECK = process.argv.includes("--check");
const at = (file) => join(ROOT, file), json = (file) => JSON.parse(readFileSync(at(file), "utf8"));
const CREDITS = "docs/brand/credits.json", SITE = "docs/brand/credits-site.json", MORE = "docs/brand/credits-more.json", ISSUES = "https://github.com/imanimal/gachamod/issues";
const POSTS = { "docs/gamebanana/posts.html": "docs/gamebanana/pictures/", "docs/caimogu/posts.html": "docs/caimogu/pictures/" };
/** Where the pictures are. */
const PICTURES = [["docs/gamebanana/pictures", /\.jpg$/], ["docs/caimogu/pictures", /\.jpg$/], ["docs/brand", /\.png$/], ["docs/brand/out", /\.(png|jpg)$/], ["site/public", /^og\.png$/], ["site/src/shots", /\.webp$/], ["site/src/clips", /\.mp4$/]];
const NAMES = { gi: "Genshin Impact", hsr: "Honkai: Star Rail", zzz: "Zenless Zone Zero", ww: "Wuthering Waves", ef: "Arknights: Endfield", hi3: "Honkai Impact 3rd", pgr: "Punishing: Gray Raven",
  p5x: "Persona 5: The Phantom X", gf2: "Girls' Frontline 2: Exilium", idv: "Identity V", ss: "Stella Sora", sp: "Silver Palace", nte: "Neverness to Everness" }, GAMES = Object.keys(NAMES);
const gameOf = new Map(Object.entries(json("docs/brand/mods.json")).map(([game, mods]) => [mods[0]._aGame._idRow, game]));

const pictures = PICTURES.flatMap(([dir, kind]) => (existsSync(at(dir)) ? readdirSync(at(dir)).filter((f) => kind.test(f)).map((f) => `${dir}/${f}`) : []));
const lists = listed();

/** The lists' text, from the mods and creators with the pictures they're in. */
function written(credits) {
  // a page's list has who made the mod. Who inspired it and whose game its models are from is in the full one
  const names = (m) => m.people.filter((p) => !/thank|requested it|inspir|commission|\bmodels?$/i.test(p.role ?? "")).map((p) => p.name);
  const blocks = Object.entries(POSTS).map(([file, dir]) => {
    const page = (game) => credits.mods.filter((m) => m.pictures.some((p) => p.startsWith(`${dir}${game}-`))).map((m) => `    ${JSON.stringify([m.id, m.name, names(m)])},`);
    const rows = GAMES.map((game) => [game, page(game)]).filter(([, mods]) => mods.length).map(([game, mods]) => `  ${game}: [\n${mods.join("\n")}\n  ],`);
    return [file, `const MODS = {\n${rows.map((r) => `${r}\n`).join("")}};`.replaceAll("<", "\\u003c")];
  });
  const link = (text, url) => (url ? `[${text.replace(/([\\[\]*_`<>|])/g, "\\$1")}](${url.replace(/[()]/g, encodeURIComponent)})` : text.replace(/([\\[\]*_`<>|])/g, "\\$1"));
  const person = (p) => `${link(p.name, p.link)}${p.role ? ` (${p.role.replace(/([\\[\]*_`<>|])/g, "\\$1")})` : ""}`;
  const md = `# Mods in the pictures

gachamod's pictures on GameBanana, Caimogu, GitHub and the website show the app full of other people's mods. Here are all
${credits.mods.length} of them, with everyone their pages give credit to. The first name is who posted the mod.

If a mod here is yours and you want it out of the pictures, [open an issue](${ISSUES})
or leave a comment on gachamod's GameBanana page.

${GAMES.filter((g) => credits.mods.some((m) => m.game === g)).map((g) => `## ${NAMES[g]}\n\n${credits.mods.filter((m) => m.game === g).map((m) => `- ${link(m.name, m.link)} by ${m.people.map(person).join(", ")}`).join("\n")}`).join("\n\n")}
${credits.creators.length ? `\n## Creators whose name or picture shows without a mod\n\n${credits.creators.map((c) => `- ${person(c)}`).join("\n")}\n` : ""}
<!-- Made by docs/brand/credits.mjs from credits.json, which also says which pictures each mod is in. -->
`;
  const onSite = (p) => p.startsWith("site/");
  const site = { games: GAMES.map((g) => ({ name: NAMES[g], mods: credits.mods.filter((m) => m.game === g && m.pictures.some(onSite)).map(({ name, link, people }) => ({ name, link, people })) })).filter((g) => g.mods.length),
    creators: credits.creators.filter((c) => c.pictures.some(onSite)).map(({ name, link }) => ({ name, link })) };
  // a picture of the website that nobody noted the mods of: whoever had credit there before keeps it
  if (pictures.some((p) => onSite(p) && !lists[p]) && existsSync(at(SITE))) {
    const old = json(SITE), all = (a, b, key) => [...a, ...b.filter((x) => !a.some((y) => y[key] === x[key]))];
    site.games = GAMES.map((g) => ({ name: NAMES[g], mods: all(site.games.find((x) => x.name === NAMES[g])?.mods ?? [], old.games.find((x) => x.name === NAMES[g])?.mods ?? [], "link") })).filter((g) => g.mods.length);
    site.creators = all(site.creators, old.creators, "link");
  }
  return { blocks, md, site: `${JSON.stringify(site, null, 1)}\n` };
}

/** What isn't as it should be. `credits`: credits.json. */
function problems(credits) {
  const out = [], mods = new Map(credits.mods.map((m) => [m.link.split(".com/")[1], m])), creators = new Map(credits.creators.map((c) => [c.link.split(".com/")[1], c]));
  for (const picture of pictures) {
    const list = lists[picture];
    if (!list) { out.push(`${picture}: nobody noted whose mods are in it. Take it again`); continue; }
    if (list.mark !== markOf(picture)) { out.push(`${picture}: changed since its mods were noted. Take it again with its script`); continue; }
    for (const id of list.shows) {
      if (/^https?:/.test(id)) out.push(`${picture}: shows ${id}, and nobody knows whose that is`);
      else if (id.startsWith("members/")) {
        const link = `https://gamebanana.com/${id}`;
        if (!creators.get(id)?.pictures.includes(picture) && !list.shows.some((m) => mods.get(m)?.people.some((p) => p.link === link))) out.push(`${picture}: shows the creator ${link}, who has no credit for it`);
      } else if (!mods.get(id)?.pictures.includes(picture)) out.push(`${picture}: shows https://gamebanana.com/${id}, which has no credit for it`);
    }
  }
  if (out.length) return out;
  const text = written(credits);
  for (const [file, block] of text.blocks) if (!readFileSync(at(file), "utf8").replaceAll("\r\n", "\n").includes(block)) out.push(`${file}: its list of mods isn't the one its pictures need`);
  if (readFileSync(at("docs/brand/credits.md"), "utf8").replaceAll("\r\n", "\n") !== text.md) out.push("docs/brand/credits.md isn't what credits.json says");
  return out;
}

if (CHECK) {
  const wrong = existsSync(at(CREDITS)) ? problems(json(CREDITS)) : [`${CREDITS} isn't there`];
  if (wrong.length) { console.log(`\nThe credits don't cover the pictures. After fixing or retaking: node docs/brand/credits.mjs\n  ${wrong.join("\n  ")}`); process.exit(1); }
  console.log(`credits: ${pictures.length} pictures checked, everyone in them has credit`);
  process.exit();
}

// ── making the lists ──

for (const dir of ["docs/gamebanana/pictures", "docs/caimogu/pictures"]) if (!pictures.some((p) => p.startsWith(dir))) { console.error(`${dir} is empty here, and its mods would lose their credit. Run node docs/brand/render.mjs first`); process.exit(1); }
const PROPERTIES = { mods: "_idRow,_sName,_sProfileUrl,_aGame,_aSubmitter,_aCredits,_sText,_bIsTrashed,_bIsWithheld,_bIsPrivate", tools: "_idRow,_sName,_sProfileUrl,_aGame,_aSubmitter,_aCredits,_sText,_bIsTrashed,_bIsWithheld,_bIsPrivate", members: "_idRow,_sName,_sProfileUrl" };

/** GameBanana's records of these ids ("mods/565408"), by id. One it doesn't have is left out. */
async function records(ids) {
  const out = new Map();
  for (const [kind, model] of [["mods", "Mod"], ["tools", "Tool"], ["members", "Member"]]) {
    const rows = ids.filter((id) => id.startsWith(`${kind}/`)).map((id) => id.split("/")[1]);
    while (rows.length) {
      const part = rows.slice(0, 50);
      const r = await fetch(`https://gamebanana.com/apiv11/${model}/Multi?_csvRowIds=${part.join(",")}&_csvProperties=${PROPERTIES[kind]}`), answer = await r.json();
      const gone = /Record \w+\.(\d+) doesn't exist/.exec(answer._aErrorData?._csvRowIds?._sErrorMessage ?? "")?.[1];
      if (gone) { rows.splice(rows.indexOf(gone), 1); continue; }
      if (!r.ok) throw new Error(`GameBanana answered ${r.status}: ${JSON.stringify(answer).slice(0, 300)}`);
      // a deleted account's mod has no submitter, and some deleted mods come as null
      for (const m of Object.values(answer)) if (m && (kind === "members" || m._aSubmitter)) out.set(`${kind}/${m._idRow}`, m);
      rows.splice(0, 50);
      await new Promise((done) => setTimeout(done, 400));
    }
  }
  return out;
}

const plain = (s) => String(s ?? "").replace(/<[^>]*>/g, "").replace(/&nbsp;/g, " ").replace(/&quot;/g, '"').replace(/&#0?39;|&apos;/g, "'").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&").replace(/\s+/g, " ").trim();
const MEMBER = "https://gamebanana.com/members/", memberIn = (link) => (link?.startsWith(MEMBER) ? link.slice(MEMBER.length) : null);
/** Jokes in a page's credits, and a car. */
const NOBODY = new Set(["651105 hi", "573902 Elysia", "740826 JESKO"]);

/** Everyone with credit on a mod's page: who posted it, its credits in their order, and who its text names. Members go
 *  by the name they have now (`members`: GameBanana's records), with the one the page gives them if that's another. */
function peopleOf(m, more, members) {
  const list = [], same = (a, b) => a.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "") === b.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
  const add = (name, role, link) => {
    // a deleted account is called Ghost and its number
    const account = plain(members.get(`members/${memberIn(link)}`)?._sName), now = account && !/^Ghost\d+$/.test(account) ? account : name;
    let who = list.find((p) => (memberIn(link) && p.link === link) || same(p.name, now) || same(p.name, name));
    if (!who) list.push(who = { name: now, roles: [], link });
    if (!same(who.name, name) && !who.roles.includes(`also ${name}`)) who.roles.unshift(`also ${name}`);
    who.link ??= link;
    if (role && !who.roles.some((r) => same(r, role))) who.roles.push(role);
  };
  const poster = plain(m._aSubmitter._sName);
  add(poster, "", MEMBER + m._aSubmitter._idRow);
  for (const [group, people] of Object.entries(m._aCredits ?? {})) for (const [name, role, id, url] of people) {
    const who = plain(name), does = plain(role);
    if (!who || NOBODY.has(`${m._idRow} ${who}`)) continue;
    // a group's name says what its people did when it isn't just "authors"
    const what = /special thanks/i.test(group) ? "special thanks" : { "Original Authors": "original author", Contributors: "contributor" }[group]
      ?? (/request/i.test(group) ? "requested it" : /image|face|weight|textur|model|design|outfit|tool/i.test(group) ? group.toLowerCase() : "");
    const to = decodeURIComponent(/linkfilter\?url=([^&]+)/.exec(url)?.[1] ?? "") || url;
    // GameBanana loses emoji: "I ♥ U" comes as "I ? U"
    add(who, does && !/^https?:| \? /.test(does) ? does : Number(id) === m._aSubmitter._idRow || same(who, poster) ? "" : what, Number(id) ? MEMBER + id : to ? (/^https?:/.test(to) ? to : `https://${to}`) : undefined);
  }
  for (const [name, role, link] of more) add(name, role, link);
  return list.map(({ name, roles, link }) => ({ name, ...(roles.length ? { role: roles.join(", ") } : {}), ...(link ? { link } : {}) }));
}

const before = existsSync(at(CREDITS)) ? json(CREDITS) : { mods: [], creators: [] }, more = json(MORE), failed = [];
const inPictures = (id) => pictures.filter((p) => lists[p]?.shows.includes(id));
const ids = [...new Set(pictures.flatMap((p) => lists[p]?.shows ?? []))], found = await records(ids.filter((id) => !/^https?:/.test(id)));
const members = await records([...new Set([...found.values()].flatMap((m) => [...Object.values(m._aCredits ?? {}).flat().map((p) => Number(p[2])), ...(more[m._idRow] ?? []).map((p) => memberIn(p[2]))]))].filter(Boolean).map((id) => `members/${id}`));
const mods = [], creators = [];
for (const id of ids) {
  if (!/^(mods|tools)\//.test(id)) continue;
  const m = found.get(id), old = before.mods.find((x) => x.link === `https://gamebanana.com/${id}`), hidden = !m || m._bIsTrashed || m._bIsWithheld || m._bIsPrivate;
  if (hidden) console.log(`  ${id} is gone from GameBanana or hidden there. Take it out of the pictures: ${inPictures(id).join(", ")}`);
  if (!m && !old) { failed.push(`${id}: no page to take its credits from`); continue; }
  const number = id.split("/")[1], game = m ? gameOf.get(m._aGame._idRow) : old.game;
  if (!game) { failed.push(`${id} is for ${m._aGame._sName}, a game mods.json doesn't have`); continue; }

  if (m && !more[number]) failed.push(`${id}: read what its page says about credit (${m._sProfileUrl}) and add who its text names to ${MORE}: "${number}": [["name", "what they did", "link"]], or [] for nobody`);
  mods.push({ game, id: Number(number), name: m ? plain(m._sName) : old.name, link: `https://gamebanana.com/${id}`, people: m ? peopleOf(m, more[number] ?? [], members) : old.people, pictures: inPictures(id) });
}
for (const id of ids.filter((x) => x.startsWith("members/"))) {
  const link = `https://gamebanana.com/${id}`, alone = inPictures(id).filter((p) => !mods.some((m) => m.pictures.includes(p) && m.people.some((x) => x.link === link)));
  if (alone.length) creators.push({ name: plain(found.get(id)?._sName) || before.creators.find((c) => c.link === link)?.name, link, pictures: alone });
}
if (failed.length) { console.log(`\nnothing written:\n  ${failed.join("\n  ")}`); process.exit(1); }

const byName = (a, b) => a.name.localeCompare(b.name, "en", { sensitivity: "base" });
const credits = { mods: mods.sort((a, b) => GAMES.indexOf(a.game) - GAMES.indexOf(b.game) || byName(a, b)), creators: creators.sort(byName) };
const text = written(credits);
const save = (file, body) => writeFileSync(at(file), existsSync(at(file)) && readFileSync(at(file), "utf8").includes("\r\n") ? body.replaceAll("\n", "\r\n") : body);
save(CREDITS, `{\n"mods": [\n${credits.mods.map((m) => JSON.stringify(m)).join(",\n")}\n],\n"creators": [${credits.creators.map((c) => `\n${JSON.stringify(c)}`).join(",")}]\n}\n`);
save("docs/brand/credits.md", text.md);
save(SITE, text.site);
for (const [file, block] of text.blocks) {
  const now = readFileSync(at(file), "utf8").replaceAll("\r\n", "\n"), next = now.replace(/^const MODS = \{\n[\s\S]*?^\};$/m, () => block);
  if (!next.includes(block)) throw new Error(`${file} has no MODS to fill`);
  if (next !== now) save(file, next);
}
console.log(`${credits.mods.length} mods and ${credits.creators.length} creators without one, in ${pictures.length} pictures`);
const wrong = problems(credits);
if (wrong.length) { console.log(`\nstill to do:\n  ${wrong.join("\n  ")}`); process.exitCode = 1; }
