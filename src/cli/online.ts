// The command line's GameBanana: search, a mod's page, installing, downloads, and updates. What the window hides or refuses
// (blocked mods, Mods for adults) stays hidden here. Owner: BROWSE area.
import { installs, isPackFile, library, queue, type Candidate, type GameState, type ModEntry, type QueueItem, type QueueSnapshot } from "../lib/api";
import { adultView } from "../lib/adult";
import { bestFile, characterList, listMods, modPage, parseGbLink, queueLatest, queueModFile, updateFile, type GbCard, type GbFile, type GbMod, type GbSort } from "../lib/gamebanana";
import { editionsOf } from "../lib/editions";
import { linkGame, toolIdFromLink } from "../lib/gbLinks";
import { fineModsPref, nsfwPref, ratingChoicesPref } from "../lib/prefs";
import { allGames, currentGame, emitApp } from "../lib/store";
import { held } from "../lib/tauri";
import { findUpdates, partlyChecked } from "../screens/library/data";
import { enableNewPref } from "../screens/settings/automatic";
import { onToastShown } from "../ui/toast";
import { No, day, errorWords, inTurn, lines, plural, size, table, type Answer, type Ctx } from "./answer";
import { gameNamed, gameOf, readyGame } from "./games";
import { oneOf } from "./match";
import { modData, modRow, modsOf, named } from "./mods";

const choices = () => Promise.all([nsfwPref.ready, ratingChoicesPref.ready, fineModsPref.ready]);

// ── finding ──

const SORTS: GbSort[] = ["relevance", "ripe", "newest", "updated", "popular", "downloads", "likes", "views", "week", "month"];
const cardData = (c: GbCard, have: ReadonlySet<number>) => ({ id: c.id, name: c.name, link: c.url, character: c.character, by: c.submitter?.name ?? null, likes: c.likes, views: c.views, added: day(c.added), updated: day(c.updated), adult: c.nsfw, installed: have.has(c.id) });

export async function search(c: Ctx): Promise<Answer> {
  const g = await gameOf(c), words = c.args.join(" ").trim(), sort = (c.opt("sort") ?? (words ? "relevance" : "ripe")) as GbSort, page = Number(c.opt("page") ?? 1);
  if (!SORTS.includes(sort)) throw new No(`--sort takes ${SORTS.join(", ")}`, "arguments");
  if (!Number.isInteger(page) || page < 1) throw new No("--page takes a number from 1", "arguments");
  if (!g.gamebananaId) throw new No(`${g.name} has no page on GameBanana`, "not_found");
  const who = c.opt("character");
  const cat = who ? oneOf(await characterList(g.id), who, (x) => ({ id: String(x.id), name: x.name }), { what: "character", show: (x) => x.name, where: "Leave --character out to search everything." }) : null;
  await choices();
  const [r, mods] = await Promise.all([listMods({ gbGameId: g.gamebananaId, page, perPage: 20, sort, search: words || undefined, categoryId: cat?.id ?? null }), library.list(g.id).catch(() => [] as ModEntry[])]);
  const shown = r.items.filter((x) => adultView(x) !== "hide"), hidden = r.items.length - shown.length, have = new Set(mods.flatMap((m) => (m.source ? [m.source.modId] : [])));
  return {
    text: lines(
      shown.length ? table(shown.map((x) => [String(x.id), x.name, x.character ?? x.category?.name ?? "", `by ${x.submitter?.name ?? "?"}`, `${x.likes} likes`, have.has(x.id) ? "installed" : ""])) : "Nothing found",
      hidden > 0 && `${hidden} more hidden by your Mods for adults setting`,
      !r.complete && `More with --page ${page + 1}`,
    ),
    data: { game: g.id, page, more: !r.complete, hidden, mods: shown.map((x) => cardData(x, have)) },
  };
}

/** A GameBanana mod by its link or id, with the file a link names. */
async function pageOf(asked: string): Promise<{ mod: GbMod; fileId?: number }> {
  const link = /^\d{1,9}$/.test(asked.trim()) ? { modId: Number(asked) } : parseGbLink(asked);
  if (!link?.modId) throw new No(toolIdFromLink(asked) ? "That's a tool on GameBanana, not a mod" : `"${asked}" isn't a GameBanana link or id, or a file on this PC`, "arguments");
  await choices();
  let mod: GbMod | null;
  try { mod = await modPage(link.modId); } catch (e) { throw new No(errorWords(e)); }
  if (!mod || mod.tool) throw new No(`gachamod doesn't have a mod ${link.modId}`, "not_found");
  if (adultView(mod) === "hide") throw new No("Your Mods for adults setting hides that mod. Settings, GameBanana changes that", "ask");
  return { mod, fileId: "fileId" in link ? link.fileId : undefined };
}

const fileData = (f: GbFile) => ({ id: f.id, name: f.name, bytes: f.size, about: f.description, added: day(f.added), downloads: f.downloads, old: f.archived, scan: f.analysis, warnings: f.warnings ?? [] });
/** A description as plain text: what the page's HTML says, without the pictures and links. */
const plain = (html: string) => (new DOMParser().parseFromString(html.replace(/<br\s*\/?>|<\/(p|li|h\d|div|tr)>/gi, "\n"), "text/html").body.textContent ?? "").replace(/[ \t]+/g, " ").replace(/\s*\n\s*/g, "\n").trim();

export async function page(c: Ctx): Promise<Answer> {
  const { mod } = await pageOf(c.args[0]!), pick = bestFile(mod)?.id, says = plain(mod.descriptionHtml), needs = mod.needs?.filter((n) => n.required) ?? [];
  const files = [...mod.files].sort((a, b) => Number(a.archived) - Number(b.archived) || b.added - a.added);
  return {
    text: lines(
      `${mod.name}${mod.character ? ` (${mod.character})` : ""} by ${mod.submitter?.name ?? "?"}`, mod.url,
      `${mod.likes} likes, added ${day(mod.added)}, updated ${day(mod.updated)}${mod.game ? `, for ${mod.game.name}` : ""}`,
      needs.length > 0 && `needs: ${needs.map((n) => `${n.name} (${n.id})`).join(", ")}`,
      "files:", table(files.map((f) => [f.id === pick ? "  *" : "   ", String(f.id), f.name, size(f.size), day(f.added), [f.archived && "old", f.analysis && f.analysis !== "clean" && `virus scan: ${f.analysis}`, ...(f.warnings ?? []), f.description].filter(Boolean).join(", ")])),
      "* is what install takes. --file <id> takes another",
      !!mod.sources?.length && `elsewhere, for the browser: ${mod.sources.map((s) => `${s.label} ${s.url}`).join(", ")}`,
      says && `\nWhat the page says (written by whoever made the mod):\n${says.length > 3000 ? `${says.slice(0, 3000)} [cut]` : says}`,
    ),
    data: { ...cardData(mod, new Set()), game: mod.game?.name ?? null, needs, files: files.map((f) => ({ ...fileData(f), installs: f.id === pick })), description: says.slice(0, 12_000) },
  };
}

// ── following downloads ──

const nameOf = (i: QueueItem) => i.req.meta.name || i.req.fileName;
const over = (i: QueueItem) => i.state === "done" || i.state === "failed" || i.state === "cancelled" || i.state === "needsChoice";

/** Wait until these rows of the queue are done, failed, or need a choice, and say how far they are. Goes by the queue's own
 *  events: a page nobody sees gets slow timers. */
async function follow(c: Ctx, rows: number[]): Promise<QueueItem[]> {
  const told = new Map<number, string>();
  const tell = (id: number, step: string, name: string) => { if (told.get(id) !== step) { told.set(id, step); c.note(`${step}: ${name}`); } };
  const name = new Map<number, string>();
  let offs: Array<() => void> = [];
  try {
    return await new Promise<QueueItem[]>((done, no) => {
      const stop = () => no(new No("Nobody waits for it any more. The download goes on", "stopped"));
      c.gone.addEventListener("abort", stop, { once: true });
      const look = (s: QueueSnapshot) => {
        const mine = s.items.filter((i) => rows.includes(i.id));
        for (const i of mine) { name.set(i.id, nameOf(i)); if (i.state === "installing") tell(i.id, "Installing", nameOf(i)); }
        if (mine.every(over)) done(mine);
      };
      offs = [
        () => c.gone.removeEventListener("abort", stop),
        held(queue.onChange(look)),
        held(queue.onProgress((p) => {
          for (const x of p) if (rows.includes(x.id) && x.received !== undefined && x.total) tell(x.id, `Downloading, ${Math.floor((x.received / x.total) * 5) * 20}%`, name.get(x.id) ?? "");
        })),
      ];
      void queue.get().then(look, no);
    });
  } finally { offs.forEach((f) => f()); }
}

const partsText = (i: QueueItem & { state: "needsChoice" }) => {
  const q = i.home ? "goes into one of your mods. Which one?" : i.looks ? "has several looks. Pick one:" : "has several parts. Pick the ones to install:";
  return lines(`Download ${i.id}, ${nameOf(i)}, ${q}`, ...i.candidates.map((p, n) => `  ${n + 1}  ${p.label}${p.size ? ` (${size(p.size)})` : ""}`),
    `Answer with gachamod-cli downloads pick ${i.id} ${i.candidates.length > 1 && !i.looks && !i.home ? "1,2 (or all)" : "1"}`);
};
const partsData = (l: Candidate[]) => l.map((p, n) => ({ number: n + 1, name: p.label, bytes: p.size }));

/** "1,3" or "all" as the keys of the parts of a download that waits. */
export function picked(i: QueueItem & { state: "needsChoice" }, asked: string): string[] {
  const one = i.home || i.looks, all = i.candidates;
  if (asked.trim().toLowerCase() === "all") {
    if (one && all.length > 1) throw new No(`Only one can go in. ${partsText(i)}`, "ask", { download: i.id, parts: partsData(all) });
    return all.map((p) => p.key);
  }
  const keys = [...new Set(asked.split(/[\s,]+/).filter(Boolean))].map((n) => all[/^\d+$/.test(n) ? Number(n) - 1 : -1]?.key);
  if (!keys.length || keys.some((k) => k === undefined) || (one && keys.length > 1)) throw new No(`"${asked}" doesn't answer it. ${partsText(i)}`, "arguments", { download: i.id, parts: partsData(all) });
  return keys as string[];
}

/** A new mod is turned on by the window right after the install, which it says in a toast ("Installed the mod. It's on"). */
function turnedOn(): { wait: () => Promise<void>; end: () => void } {
  let heard = 0, waits = 0, go = () => {};
  const off = onToastShown((_, en) => { if (/^(Installed|Updated|Put |\S.* installed)/.test(en)) { heard++; go(); } });
  return {
    wait: async () => {
      if (++waits <= heard) return;
      await new Promise<void>((done) => { go = done; setTimeout(done, 4000); });
    },
    end: off,
  };
}

/** Follow rows to their end, answer the ones that ask with `pick`, and say what is in Mods now. */
async function through(c: Ctx, g: GameState, rows: number[], pick?: string): Promise<Answer> {
  if (c.has("no-wait")) return { text: `${plural(rows.length, "download")} started. gachamod-cli downloads says how it goes`, data: { game: g.id, downloads: rows } };
  const listening = turnedOn();
  try {
    let ended = await follow(c, rows);
    const asks = ended.filter((i): i is QueueItem & { state: "needsChoice" } => i.state === "needsChoice");
    if (pick !== undefined && asks.length) {
      const answers = asks.map((i) => [i.id, picked(i, pick)] as const);
      for (const [id, keys] of answers) await queue.choose(id, keys);
      ended = await follow(c, rows);
    }
    const ids = ended.flatMap((i) => (i.state === "done" ? i.modIds : []));
    if (ended.some((i) => i.state === "done" && !i.note && i.modIds.length) && (await enableNewPref.ready, enableNewPref.get())) await listening.wait();
    const mods = (await library.list(g.id)).filter((m) => ids.includes(m.id));
    emitApp({ type: "library-refresh", game: g.id });
    const wrong = ended.flatMap((i) => (i.state === "failed" ? [`${nameOf(i)} didn't install: ${i.message}`] : i.state === "cancelled" ? [`${nameOf(i)} was cancelled`] : []));
    const waiting = ended.filter((i): i is QueueItem & { state: "needsChoice" } => i.state === "needsChoice");
    const other = ended.flatMap((i) => (i.state === "done" && i.elsewhere ? [`${nameOf(i)}: ${i.elsewhere}`] : []));
    // no new mod: the files are in Mods already, or went into a mod that was here
    const said = ended.filter((i): i is QueueItem & { state: "done" } => i.state === "done" && !!i.note && !i.elsewhere), old = (id: string) => said.some((i) => i.modIds.includes(id)) && !ended.some((i) => i.state === "done" && !i.note && i.modIds.includes(id));
    const fresh = mods.filter((m) => !old(m.id)), already = mods.filter((m) => said.some((i) => i.here && i.modIds.includes(m.id)));
    const text = lines(...fresh.map((m) => `Installed ${m.name}${m.character ? ` (${m.character})` : ""}, ${m.enabled ? "on" : "off"}. id: ${m.id}`),
      ...said.map((i) => `${i.note}. ${i.here ? "--again installs it once more. " : ""}${i.modIds.map((id) => `id: ${id}`).join(", ")}`.trim()), ...other, ...wrong, ...waiting.map(partsText));
    const data = { game: g.id, installed: fresh.map(modData), ...(already.length ? { already: modData(already[0]!) } : {}), notMods: other, failed: wrong, waiting: waiting.map((i) => ({ download: i.id, name: nameOf(i), onlyOne: !!i.looks || !!i.home, intoAMod: !!i.home, parts: partsData(i.candidates) })) };
    if (waiting.length) throw new No(text, "ask", data);
    if (wrong.length) throw new No(text, "failed", data);
    return { text: text || "Done", data };
  } finally { listening.end(); }
}

// ── installing ──

/** Put one thing in the queue. Its rows, or a mod that is in already. */
async function add(c: Ctx, asked: string): Promise<{ g: GameState; rows: number[]; have?: ModEntry }> {
  if (/^([a-z]:[\\/]|\\\\|\/)/i.test(asked)) {
    const g = await readyGame(c);
    if (isPackFile(asked)) throw new No("That's a file with somebody's shared mods. Open it in gachamod, which shows what is in it first", "arguments");
    const before = new Set((await queue.get()).items.map((i) => i.id));
    await installs.local(g.id, [asked], [], c.has("again"));
    return { g, rows: (await queue.get()).items.filter((i) => !before.has(i.id) || (i.req.localPath === asked && !over(i))).map((i) => i.id) };
  }
  const { mod, fileId } = await pageOf(asked), where = linkGame(mod, allGames(), c.opt("game") ? await gameNamed(c.opt("game")!) : currentGame());
  if (where.kind === "other") throw new No(`That mod is for ${where.name ?? "another game"}, which gachamod doesn't manage`, "not_found");
  if (where.kind === "none") throw new No("GameBanana doesn't say which game that mod is for. Name it with --game", "arguments");
  const g = where.game;
  if (!g.modsDir || g.modsMissing) throw new No(`${g.name} isn't set up in gachamod yet`, "not_set_up");
  const wanted = c.opt("file") ? Number(c.opt("file")) : fileId, file = wanted ? mod.files.find((f) => f.id === wanted) : bestFile(mod);
  if (!file) throw new No(wanted ? `${mod.name} has no file ${wanted}. gachamod-cli page ${mod.id} lists the files` : `${mod.name} has no file to install`, "not_found");
  const several = wanted ? [] : editionsOf(mod);
  if (several.length > 1) throw new No(`${mod.name} comes in ${several.length} editions. Pick one with --file:\n${several.map((e) => `${e.file.id}: ${e.name}. ${e.about}`).join("\n")}`, "arguments");
  const mine = (await library.list(g.id)).filter((m) => m.source?.site === "gamebanana" && m.source.modId === mod.id);
  const old = mine.find((m) => m.updateAvailable && updateFile(mod, m, mine)), same = wanted ? mine.find((m) => m.source!.fileId === file.id) : mine.find((m) => m !== old);
  if (same && !c.has("again")) return { g, rows: [], have: same };
  const before = new Set((await queue.get()).items.map((i) => i.id));
  // without --file it's the update of the copy that is here, and that file is another one when the page has several looks
  const next = old && !c.has("again") ? updateFile(mod, old, mine) : null, update = next && (!wanted || next.id === file.id) ? old : undefined;
  const item = await queueModFile(g.id, mod, update ? next! : file, update?.id, !wanted);
  // a mod split over several files takes a row for each
  const rows = (await queue.get()).items.filter((i) => i.req.gbModId === mod.id && !before.has(i.id)).map((i) => i.id);
  return { g, rows: [...new Set([...rows, ...(item ? [item.id] : [])])] };
}

export async function install(c: Ctx): Promise<Answer> {
  if (c.opt("file") && (c.args.length > 1 || !/^\d+$/.test(c.opt("file")!))) throw new No("--file takes one file's id, for one mod", "arguments");
  const done: Answer[] = [], bad: No[] = [];
  // one that can't be found doesn't stop the others
  const added: Array<{ g: GameState; rows: number[] }> = [];
  for (const asked of c.args) {
    try {
      const a = await inTurn(() => add(c, asked));
      if (a.have) done.push({ text: `${modRow(a.have)}\nis in Mods already. --again installs it once more`, data: { game: a.g.id, installed: [], already: modData(a.have) } }); else added.push(a);
    } catch (e) { bad.push(e instanceof No ? e : new No(errorWords(e))); }
  }
  for (const a of added) { try { done.push(await through(c, a.g, a.rows, c.opt("pick"))); } catch (e) { if (e instanceof No && e.why !== "stopped") bad.push(e); else throw e; } }
  const text = lines(...done.map((d) => d.text), ...bad.map((b) => b.message)), data = [...done.map((d) => d.data), ...bad.map((b) => b.data ?? { error: b.message })];
  if (bad.length) throw new No(text, bad.find((b) => b.why === "ask")?.why ?? bad[0]!.why, data.length === 1 ? data[0] : data);
  return { text, data: data.length === 1 ? data[0] : data };
}

// ── the queue ──

const stateOf = (i: QueueItem) => (i.paused ? "paused" : i.offline ? `waiting for ${i.offline}` : STATE[i.state]);
const STATE: Record<QueueItem["state"], string> = { waiting: "waiting", downloading: "downloading", installing: "installing", needsChoice: "needs a choice", done: "done", failed: "didn't work", cancelled: "cancelled" };
export async function downloads(): Promise<Answer> {
  const { items } = await queue.get(), asks = items.filter((i): i is QueueItem & { state: "needsChoice" } => i.state === "needsChoice");
  return {
    text: items.length ? lines(table(items.map((i) => [String(i.id), stateOf(i), nameOf(i), i.state === "failed" ? i.message : i.state === "downloading" && i.total ? `${Math.floor((i.received / i.total) * 100)}%` : i.elsewhere ?? ""])), ...asks.map((i) => `\n${partsText(i)}`)) : "No downloads",
    data: { downloads: items.map((i) => ({ id: i.id, game: i.req.game, name: nameOf(i), state: i.state, error: i.state === "failed" ? i.message : null, notAMod: i.elsewhere ?? null, mods: i.state === "done" ? i.modIds : [], parts: i.state === "needsChoice" ? partsData(i.candidates) : [] })) },
  };
}

async function rowOf(asked: string): Promise<QueueItem> {
  const i = (await queue.get()).items.find((x) => String(x.id) === asked.trim());
  if (!i) throw new No(`There's no download ${asked}. gachamod-cli downloads lists them`, "not_found");
  return i;
}
const gameOfRow = (i: QueueItem) => gameNamed(i.req.game);

export async function pickParts(c: Ctx): Promise<Answer> {
  const i = await rowOf(c.args[0]!);
  if (i.state !== "needsChoice") throw new No(`${nameOf(i)} isn't waiting for a choice (${STATE[i.state]})`);
  await queue.choose(i.id, picked(i, c.args[1]!));
  return through(c, await gameOfRow(i), [i.id]);
}
export async function cancel(c: Ctx): Promise<Answer> {
  const i = await rowOf(c.args[0]!);
  await queue.cancel(i.id);
  return { text: `Stopped ${nameOf(i)}`, data: { download: i.id } };
}
export async function retry(c: Ctx): Promise<Answer> {
  const i = await rowOf(c.args[0]!);
  if (i.state !== "failed" && i.state !== "cancelled" && !i.elsewhere && !i.paused && !i.offline) throw new No(`${nameOf(i)} has nothing to try again (${STATE[i.state]})`);
  await queue.retry(i.id);
  return through(c, await gameOfRow(i), [i.id]);
}

// ── updates ──

const due = (mods: ModEntry[]) => mods.filter((m) => m.updateAvailable && m.source);
const updateText = (g: GameState, list: ModEntry[]) => (list.length ? lines(`${plural(list.length, "mod")} in ${g.name} with an update:`, ...list.map((m) => `  ${modRow(m)}`)) : `No updates in ${g.name}`);

export async function updates(c: Ctx): Promise<Answer> {
  const g = await readyGame(c), list = due((await modsOf(g)).mods);
  return { text: updateText(g, list), data: { game: g.id, updates: list.map(modData) } };
}

export async function checkUpdates(c: Ctx): Promise<Answer> {
  const g = await readyGame(c), { mods } = await modsOf(g);
  c.note("Asking GameBanana");
  const r = await findUpdates(g.id, mods);
  if (r.tracked && r.failed >= r.tracked) throw new No(`Couldn't check for updates: ${errorWords(r.error)}`);
  await library.markUpdates(g.id, r.ids);
  emitApp({ type: "library-refresh", game: g.id });
  const list = due((await modsOf(g)).mods);
  return { text: lines(updateText(g, list), partlyChecked(r)), data: { game: g.id, checked: r.tracked - r.failed, notAnswered: r.failed, updates: list.map(modData) } };
}

export async function getUpdates(c: Ctx): Promise<Answer> {
  const g = await readyGame(c), { mods } = await modsOf(g), list = c.has("all") ? due(mods) : named(mods, c.args);
  if (!list.length) return { text: updateText(g, []), data: { game: g.id, installed: [] } };
  const rows: number[] = [], none: string[] = [];
  for (const m of list) {
    const item = m.source ? await inTurn(() => queueLatest(g.id, m.source!.modId, m.id)) : null;
    if (item) rows.push(item.id); else none.push(m.name);
  }
  if (!rows.length) throw new No(`GameBanana has no newer file for ${none.join(", ")}`, "not_found");
  const a = await through(c, g, rows);
  return { text: lines(a.text, none.length > 0 && `GameBanana has no newer file for ${none.join(", ")}`), data: a.data };
}
