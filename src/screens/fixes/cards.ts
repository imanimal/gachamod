// What Mods > Problems shows, as cards: one for each mod with something wrong (its files, a game update, or both), one for
// each group of mods that change the same parts, and one for each key two mods share. A card goes under To fix when there is
// something to press that can help, under No fix when gachamod has nothing for it, and under Ignored once it is set aside.
// Fix all takes the cards whose fix was checked, Try all the ones nobody checked. No React and no store here, so the tests
// can feed it. Owner: FIXES area.
import type { ConflictGroup, FixVotes, KeyClash, ModEntry, ModHealthRow, ModProblems, Problem } from "../../lib/api";
import type { Hold } from "../../lib/holds";
import { fileFix, fileKey, needsDownload, type FixState } from "../modtools/fixKinds";
import { keptProblems, showsKind, textMatches, type ProblemFilter } from "./filter";

export type FixView = "fix" | "none" | "ignored" | "history";

/** The card's one button. "fix": the checked fixes; "back": take back a wrong fix of gachamod's own; "update": the author has a
 *  newer file; "choose": the player says what stays; "try": fixes nobody checked; "go": somewhere else has it; "download": get
 *  the mod again, for one that has a page; "wait": turn it off until the author updates it; "again": a fix that
 *  didn't help before; "gate": make the keys work only while the mod is on screen; "free": give free keys to mods
 *  that can be on screen together; "open": only its details. */
export type Act = "fix" | "back" | "update" | "choose" | "try" | "go" | "download" | "wait" | "again" | "gate" | "free" | "open";

interface Base {
  /** The card in its view, and in the selection. */
  id: string;
  act: Act;
  view: "fix" | "none";
  /** Any of its mods is on. */
  on: boolean;
}
/** A mod with something wrong. `lint` keeps only the problems shown, for the fixes to go by. */
export interface ModCard extends Base { type: "mod"; modId: string; name: string; mod?: ModEntry; health: ModHealthRow | null; lint: ModProblems | null; newer: boolean;
  /** Turn off and wait turned it off: Show again turns it on too. */
  waits?: boolean }
export interface ConflictCard extends Base { type: "conflict"; group: ConflictGroup; mods: Array<{ modId: string; name: string; mod?: ModEntry }> }
/** Every key the same mods share. */
export interface KeysCard extends Base { type: "keys"; clashes: KeyClash[]; mods: Array<{ modId: string; name: string; mod?: ModEntry }> }
export type Card = ModCard | ConflictCard | KeysCard;

export interface Found {
  mods: ReadonlyMap<string, ModEntry>;
  lint: ModProblems[]; health: ModHealthRow[]; conflicts: ConflictGroup[]; clashes: KeyClash[];
}
/** What the player set aside. */
export interface Aside {
  holds: Record<string, Hold>;
  file: (modId: string, p: Problem) => boolean;
  clash: (c: KeyClash) => boolean;
}

/** A mod's fix that the player said doesn't work, by its problem. */
export const failedFile = (isFailed: (modId: string, fix: string) => boolean) => (modId: string, p: Problem) => !!p.fix && isFailed(modId, fileKey(p.fix));

/** What can be done about what a game update broke. */
export function updateFix(r: ModHealthRow): FixState {
  if (r.failed) return "again";
  if (r.status === "unfixable") return !r.tool ? "none" : r.tried || r.needsAuthor ? "again" : r.reviewed || r.auto ? "fix" : "try";
  return r.reviewed || r.auto ? "fix" : "try";
}

/** Every state on a card, the game update's first. `failed`: whether a fix of the mod's files didn't work here before. */
const statesOf = (health: ModHealthRow | null, problems: Problem[], failed: (p: Problem) => boolean): FixState[] =>
  [...(health ? [updateFix(health)] : []), ...problems.map((p) => fileFix(p, failed(p)))];

function actOf(health: ModHealthRow | null, problems: Problem[], states: FixState[], newer: boolean, linked: boolean): Pick<Base, "act" | "view"> {
  const has = (s: FixState) => states.includes(s);
  const bad = problems.some((p) => p.severity === "bad");
  // only its author can repair it: nothing else that is wrong gets the mod to show before that
  if (health?.status === "unfixable" && (health.needsAuthor || !health.tool)) return newer ? { act: "update", view: "fix" } : { act: "wait", view: "none" };
  if (has("fix")) return { act: health?.wrong && !health.swaps && !problems.length ? "back" : "fix", view: "fix" };
  if (newer && (health || bad)) return { act: "update", view: "fix" };
  if (has("choose")) return { act: "choose", view: "fix" };
  if (has("try")) return { act: "try", view: "fix" };
  if (has("go")) return { act: "go", view: "fix" };
  // a mod that came from nowhere has nothing to download again, and looking for one by its name is no fix
  if (bad && linked && needsDownload(problems)) return { act: "download", view: "fix" };
  if (health?.status === "unfixable") return { act: "wait", view: "none" };
  if (has("again")) return { act: "again", view: "none" };
  // a missing file that rarely shows in game: a new download may bring it, so it's offered, but nobody has to fix it
  if (linked && needsDownload(problems)) return { act: "download", view: "none" };
  return { act: "open", view: "none" };
}

const RANK: Record<Act, number> = { fix: 0, back: 0, gate: 0, free: 0, update: 1, choose: 2, try: 3, go: 4, download: 5, wait: 6, again: 7, open: 8 };
const byName = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });
/** The mod, or a part of it, doesn't show in the game: an update broke it or its files are broken. */
export const notWorking = (c: ModCard) => c.health?.status === "unfixable" || c.health?.status === "broken" || !!c.lint?.problems.some((p) => p.severity === "bad");
const badly = (c: Card) => (c.type === "mod" ? notWorking(c) : c.type === "conflict");
export const titleOf = (c: Card) => (c.type === "mod" ? c.name : c.mods[0]?.name ?? "");
/** What is broken before keys that clash, and there mods that are on first, then what shows wrong in game, then what one press fixes. */
const order = (a: Card, b: Card) => Number(a.type === "keys") - Number(b.type === "keys") || Number(b.on) - Number(a.on) || Number(badly(b)) - Number(badly(a)) || RANK[a.act] - RANK[b.act] || byName.compare(titleOf(a), titleOf(b));

export interface Cards { fix: Card[]; none: Card[]; ignored: Card[] }

/** The cards the search and the filter keep. `failed(modId, p)`: this fix of the mod's files didn't work here before. `say`
 *  gives a problem's text in the player's language, for the search. */
export function buildCards(f: Found, aside: Aside, filter: ProblemFilter, words: string[], failed: (modId: string, p: Problem) => boolean, say: (text: string) => string): Cards {
  const out: Cards = { fix: [], none: [], ignored: [] };
  const mods = new Map<string, { name: string; enabled: boolean; lint?: ModProblems; health?: ModHealthRow }>();
  for (const m of f.lint) mods.set(m.modId, { name: m.name, enabled: m.enabled, lint: m });
  for (const r of f.health) {
    if (r.status === "fixed") continue;
    mods.set(r.modId, { ...(mods.get(r.modId) ?? { name: r.name, enabled: r.enabled }), health: r });
  }
  for (const [modId, x] of mods) {
    const mod = f.mods.get(modId);
    const name = mod?.name ?? x.name, on = mod?.enabled ?? x.enabled;
    const hold = aside.holds[modId]?.kind;
    const problems = keptProblems(filter, words, name, mod?.character, (x.lint?.problems ?? []).filter((p) => p.severity !== "info"), (p) => say(p.detail));
    const health = x.health && showsKind(filter, "update") && (!words.length || textMatches(words, [name, mod?.character, ...x.health.reasons.map(say)])) ? x.health : null;
    const quiet = problems.filter((p) => hold === "ignore" || aside.file(modId, p));
    const loud = problems.filter((p) => !quiet.includes(p));
    const put = (into: "shown" | "ignored", h: ModHealthRow | null, list: Problem[]) => {
      if (!h && !list.length) return;
      const newer = !!mod?.updateAvailable && !!mod.source;
      const card: ModCard = {
        type: "mod", id: `m:${modId}`, modId, name, mod, health: h, newer, on,
        lint: x.lint && list.length ? { ...x.lint, name, problems: list } : null,
        ...(into === "ignored" && h && aside.holds[modId]?.off && !on ? { waits: true } : {}),
        ...actOf(h, list, statesOf(h, list, (p) => failed(modId, p)), newer, !!(mod?.source ?? x.lint?.source)),
      };
      out[into === "ignored" ? "ignored" : card.view].push(card);
    };
    put("shown", hold ? null : health, loud);
    put("ignored", hold ? health : null, quiet);
  }
  const several = (ids: Array<{ modId: string; name: string }>) => [...new Map(ids.map((m) => [m.modId, { modId: m.modId, name: f.mods.get(m.modId)?.name ?? m.name, mod: f.mods.get(m.modId) }])).values()];
  if (showsKind(filter, "conflicts")) {
    for (const g of f.conflicts) {
      if (!textMatches(words, [g.character, ...g.mods.map((m) => m.name), ...(g.mods[0]?.parts ?? [])])) continue;
      out[g.ignored ? "ignored" : "fix"].push({ type: "conflict", id: `c:${g.mods.map((m) => m.modId).sort().join("+")}`, group: g, mods: several(g.mods), act: "choose", view: "fix", on: true });
    }
  }
  if (showsKind(filter, "keys")) {
    // the keys the same mods share, and that the same thing ends, are one card
    const shared = new Map<string, KeyClash[]>();
    for (const c of f.clashes) {
      if (!textMatches(words, [c.label, ...c.keys.flatMap((k) => [k.name, k.character, k.what])])) continue;
      const at = `${aside.clash(c) ? "ignored" : "fix"}|k:${clashIds(c)}${endsBy(c)}`;
      shared.set(at, [...(shared.get(at) ?? []), c]);
    }
    for (const [at, clashes] of shared) {
      const cut = at.indexOf("|");
      out[at.slice(0, cut) as "ignored" | "fix"].push({ type: "keys", id: at.slice(cut + 1), clashes, mods: several(clashes.flatMap((c) => c.keys)), act: keysAct(clashes), view: "fix", on: true });
    }
  }
  for (const l of Object.values(out) as Card[][]) l.sort(order);
  return out;
}

/** What kinds of things are wrong on a card. A missing file that breaks the mod is another kind than one nobody notices. */
export const kindsOf = (c: Card): string[] => (c.type !== "mod" ? [c.type] : [...new Set([...(c.health ? [`update:${c.health.status}`] : []), ...(c.lint?.problems ?? []).map((p) => `${p.kind}:${p.severity}`)])]);
/** This card and the others that have nothing wrong but what it has: setting them aside together hides nothing else. */
export const similar = (c: Card, list: readonly Card[]): Card[] => { const mine = new Set(kindsOf(c)); return list.filter((x) => x.id === c.id || kindsOf(x).every((k) => mine.has(k))); };

/** The check where it ends the clash. Mods that can be on screen together get free keys, and where none is free the player gives one. */
const keysAct = (l: KeyClash[]): Act => (l.every((c) => c.fix === "check") ? "gate" : l.some((c) => c.keys.some((k) => k.moves && k.to)) ? "free" : "choose");
/** The names of what these mods both change, without the hashes. Empty when the files don't name them. */
export const sharedNames = (g: ConflictGroup): string[] => [...new Set((g.mods[0]?.parts ?? []).map((p) => partName(p)).filter((n): n is string => !!n))];
/** "Hair (0a1b2c3d)" is Hair; a hash alone has no name. */
export const partName = (p: string): string | null => (/^[0-9a-f]{8,}$/i.test(p) ? null : p.replace(/ \([0-9a-f]{8}\)$/i, ""));

const clashIds = (c: KeyClash) => [...new Set(c.keys.map((k) => k.modId))].sort().join("+");
/** The same mods can share a key in both ways, which are two things to fix. */
const endsBy = (c: KeyClash) => (c.fix === "check" ? "|check" : "");
/** A clash is its key plus the mods sharing it, so another mod joining it is a new one. */
export const clashKey = (c: KeyClash) => `${c.label}|${clashIds(c)}${endsBy(c)}`;

/** How many things are wrong on a card. */
export const countOf = (c: Card) => (c.type === "mod" ? (c.health ? 1 : 0) + (c.lint?.problems.length ?? 0) : 1);

/** What a mod's card is about, which its details name first too: the problem of its files its button does something about, or
 *  null for what a game update did. */
export function mainOf(c: ModCard): Problem | null {
  const list = c.lint?.problems ?? [];
  if (c.act === "download") { const p = list.filter((x) => needsDownload([x])); return p.find((x) => x.severity === "bad") ?? p[0] ?? null; }
  const want = c.act === "back" ? "fix" : c.act === "fix" || c.act === "try" || c.act === "choose" || c.act === "go" ? c.act : null;
  const mine = want ? list.filter((p) => fileFix(p) === want) : [];
  if (c.health && (!want || updateFix(c.health) === want || !mine.length)) return null;
  return mine.find((p) => p.severity === "bad") ?? mine[0] ?? list.find((p) => p.severity === "bad") ?? list[0] ?? null;
}

/** What one fix run does: single problems in mods' files, and mods to bring over a game update. */
export interface Jobs { files: Array<{ m: ModProblems; p: Problem }>; updates: string[] }
export const jobCount = (j: Jobs) => new Set([...j.files.map((x) => x.m.modId), ...j.updates]).size;

/** What Fix ("fix": checked) or Try ("try": nobody checked it) does with these cards. A card is tried only when nothing
 *  better is on it: its checked fixes are Fix's, a newer file or a choice is the player's. `leave`: mods excluded from
 *  automatic fixes, which a run over several mods never touches. "again": what didn't help before. A fix that didn't work for most players
 *  is only made on its own card. */
export function jobsOf(cards: readonly Card[], how: "fix" | "try" | "again", failed: (modId: string, p: Problem) => boolean, leave: ReadonlySet<string> = new Set()): Jobs {
  const jobs: Jobs = { files: [], updates: [] }, out = (v: FixVotes | null | undefined) => cards.length > 1 && !!v?.fails;
  for (const c of cards) {
    if (c.type !== "mod" || leave.has(c.modId)) continue;
    if (how === "fix" ? c.act !== "fix" && c.act !== "back" : how === "try" && c.act !== "try") continue;
    for (const p of c.lint?.problems ?? []) if (fileFix(p, failed(c.modId, p)) === how && !out(p.votes)) jobs.files.push({ m: c.lint!, p });
    if (c.health && updateFix(c.health) === how && !out(c.health.votes)) jobs.updates.push(c.modId);
  }
  return jobs;
}
