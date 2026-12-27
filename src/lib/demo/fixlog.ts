// The demo's history of fixes (Mods > Problems, History): a few from before in every state, and every fix made in this page
// load. `?problems=<n>` in the address gives a game that many mods with something wrong: 0, 1, or a lot of copies of its own
// mods, to see how the page holds up. Owner: FIXES area.
import type { FixMade, FixVotes, ModEntry } from "../api";
import { demoDb, demoNow } from "./db";

const asked = typeof location === "undefined" ? null : new URLSearchParams(location.search).get("problems");
/** How many mods should have a problem; null for the demo's own few. */
export const problemsAsked = asked === null || asked === "" ? null : Math.max(0, Number(asked) || 0);

const LONG = "The Very Long Name Of A Mod That Somebody Uploaded With Every Single Feature It Has In Its Title v2.4 (Bodysuit, Jacket, Toggles, HD Textures)";
/** Copies of a game's mods, so there are enough of them for `?problems=300`. */
export function demoCrowd(game: string): ModEntry[] {
  const list = demoDb.mods.get(game) ?? [];
  if (!problemsAsked || list.length >= problemsAsked || !list.length || list.some((m) => m.id.includes("x"))) return list;
  const own = list.length;
  for (let i = own; i < problemsAsked; i++) {
    const m = list[i % own]!;
    list.push({ ...m, id: `${m.id}x${i}`, name: i % 9 === 0 ? `${LONG} ${i}` : `${m.name} ${i}`, enabled: i % 4 !== 0, path: `${m.path} ${i}`, relPath: `${m.relPath} ${i}` });
  }
  return list;
}

/** What the demo's other players said. Some fixes have too few answers, so nothing is said about those. */
export const demoVotes = (yes: number, no: number, own = false): FixVotes => ({ yes, no, own, fails: no > yes });

const logs = new Map<string, FixMade[]>();
/** When each game was closed last, and the questions put away. The seeded fixes were made before that. */
const closed = new Map<string, number>(), away = new Set<string>();
export const demoPlayed = (game: string) => { closed.set(game, demoNow()); };
/** The last fix of a mod, once the game was closed since (gacha-core votes.rs `question`). */
export function demoQuestion(game: string, modId: string): FixMade | null {
  const last = demoHistory(game).find((x) => x.modId === modId && x.backup && !x.undone);
  return last && demoDb.mods.get(game)?.find((m) => m.id === modId)?.enabled && last.vote == null && !last.moved && !last.gone && !away.has(`${game}|${last.id}`) && last.at <= (closed.get(game) ?? demoNow() - 1800) ? last : null;
}
export const demoPutAway = (game: string, id: number) => { away.add(`${game}|${id}`); };
export function demoVote(game: string, id: number, vote: boolean | null) { logs.set(game, demoHistory(game).map((x) => (x.id === id ? { ...x, vote } : x))); }
/** A copy taken by a restore -> the backup it stands for: the entry's own, or its redo. */
const alias = new Map<string, string>();
let seq = 100;

function seeded(game: string): FixMade[] {
  const list = demoDb.mods.get(game) ?? [], now = demoNow(), day = 86_400;
  const of = (i: number) => list[Math.min(i, list.length - 1)]!;
  if (list.length < 4 || problemsAsked === 0) return [];
  let id = 1;
  const e = (m: ModEntry | null, ago: number, what: (name: string) => string, over: Partial<FixMade> = {}): FixMade => ({
    id: id++, modId: m?.id ?? "gone", name: m?.name ?? "Maid Ellen (old)", at: now - ago, what: what(m?.name ?? "Maid Ellen (old)"), tool: "", files: 1, backup: `old-${game}-${id}`, gone: false, undone: false, moved: false,
    redo: null, touched: ["mod.ini"], fix: "zzz/3.0/belle", vote: null, votes: null, ...over,
  });
  const fixed = (n: number) => (name: string) => `Fixed ${name} for the game update (${n} hashes)`;
  return [
    e(of(0), 40 * 60, () => "merged.ini now uses Textures/Body.dds", { votes: demoVotes(41, 4) }),
    e(of(9), 3 * 3600, fixed(4), { votes: demoVotes(18, 1, true) }), e(of(10), 3 * 3600 + 1, fixed(12), { votes: demoVotes(12, 33) }), e(of(11), 3 * 3600 + 2, () => "Turned off 2 old copies", { files: 4 }),
    e(of(12), day + 3600, (name) => `Ran ZZZ Mod Fixer on ${name}`, { tool: "ZZZ Mod Fixer", files: 0, backup: null, touched: [] }),
    e(of(13), day + 7200, (name) => `Ran ZZZ Mod Fixer on ${name}`, { tool: "ZZZ Mod Fixer", files: 6, touched: ["mod.ini", "Body.buf"] }),
    e(of(14), 4 * day, fixed(7), { undone: true, redo: `old-redo-${game}` }),
    e(of(15), 6 * day, fixed(3), { gone: true }), e(null, 9 * day, fixed(2)), e(of(16), 12 * day, () => "Added the ORFix call to Body.ini", { moved: true }),
  ];
}

export function demoHistory(game: string): FixMade[] {
  if (!logs.has(game)) logs.set(game, seeded(game));
  return [...logs.get(game)!].sort((a, b) => b.at - a.at || b.id - a.id);
}
/** The backups of the seeded run over three mods, for the setting that keeps them (screens/fixes/data.ts). */
export const demoRuns = () => JSON.stringify(Object.fromEntries([...demoDb.mods.keys()].map((g) => [g, [[3, 4, 5].map((n) => `old-${g}-${n}`)]])));

/** Write a fix down. `backup` null: nothing was changed. */
export function demoNoteFix(game: string, m: ModEntry, what: string, backup: string | null, files: string[], tool = "") {
  demoHistory(game);
  logs.set(game, [...logs.get(game)!, { id: seq++, modId: m.id, name: m.name, at: demoNow(), what, tool, files: files.length, backup, gone: false, undone: false, moved: false, redo: null, touched: files, fix: "zzz/3.0/belle", vote: null, votes: demoVotes(41, 4) }]);
}

/** A backup was restored and `copy` taken before it. */
export function demoRestored(id: string, copy: string) {
  const real = alias.get(id) ?? id;
  for (const [game, list] of logs) {
    const hit = list.find((x) => x.backup === real || x.redo === real);
    if (!hit) continue;
    const undone = hit.backup === real;
    if (!undone) alias.set(copy, hit.backup!);
    logs.set(game, list.map((x) => (x === hit ? { ...x, undone, redo: undone ? copy : null } : x)));
    return true;
  }
  return false;
}
