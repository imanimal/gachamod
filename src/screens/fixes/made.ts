// The fixes made on a game's mods, for History in Mods > Problems: how each went, which fix it was, what undoing it takes
// along, and the parts the list is in (by days, and one for each run over several mods). No React and no store here, so
// the tests can feed it. Owner: FIXES area.
import type { FixMade, ModEntry, ModHealthRow } from "../../lib/api";
import { updateKey, type FailedFix } from "../../lib/failedFixes";
import { t, tb, tn } from "../../lib/i18n";
import { oxford } from "../../lib/notes";

/** How a fix went. "worked": the check finds nothing wrong any more; "still": it does; "nothing": no file changed; "undone";
 *  "wrong": the player said it doesn't work. */
export type Outcome = "worked" | "still" | "nothing" | "undone" | "wrong";
/** Why an entry has no Undo: the backup was deleted, the mod's files moved, the mod was updated or removed since. */
export type NoUndo = "gone" | "moved" | "updated" | "removed";

export interface Made extends FixMade {
  mod?: ModEntry;
  outcome: Outcome;
  failed?: FailedFix;
  noUndo?: NoUndo;
}

const HASHES = /^Fixed .* for the game update(?: \((\d+) hash(?:es)?\))?$/s;
const BACK = /^Took back the wrong fix in /;
/** What a backup says about a fix of the mod's files -> the key the check's fix has (modtools/fixKinds.ts fileKey). */
const FILES: Array<[RegExp, string]> = [
  [/^(.+) now uses .+$/s, "point"], [/^Added the ORFix call to /, "orfix"], [/^Turned off (?:the old copy .+|\d+ old copies)$/s, "copies"],
  [/^Turned off (.+)$/s, "off"], [/^Kept (.+?) on and turned off .+$/s, "keep"], [/^Set up the missing variables in (.+)$/s, "declare"],
  [/^Closed the open if in (.+)$/s, "endif"], [/^Gave the second sections in (.+) their own names$/s, "rename"], [/^Changed the key of \[.+?\] in (.+) from \S.* to \S.*$/s, "key"],
];

/** Which fix an entry was, to know the same one when it's offered again. Null for one nothing offers by itself: a fixer
 *  that ran is remembered by the check already, and files put in from another download were the player's pick. */
export function fixKey(m: Pick<FixMade, "what" | "tool">): string | null {
  if (m.tool) return null;
  const h = HASHES.exec(m.what);
  if (h) return updateKey(Number(h[1] ?? 0));
  for (const [re, kind] of FILES) {
    const hit = re.exec(m.what);
    if (hit) return `${kind}:${kind === "copies" || kind === "orfix" ? "" : hit[1] ?? ""}`;
  }
  return null;
}

/** For a game update: gachamod's own swap or a fixer, not a repair of the files. */
const forUpdate = (m: FixMade) => !!m.tool || HASHES.test(m.what);

/** What was done, without the mod's name, which stands above it. */
export function whatWasDone(m: Pick<FixMade, "what" | "tool" | "backup">): string {
  if (m.tool) return t("Ran {tool}", { tool: m.tool });
  const n = Number(HASHES.exec(m.what)?.[1] ?? 0);
  if (n) return tn(n, "Swapped {n} outdated hash", "Swapped {n} outdated hashes");
  if (HASHES.test(m.what)) return t("Brought the .ini up to the game update");
  if (BACK.test(m.what)) return t("Took back a wrong fix");
  return tb(m.what);
}

/** The same with the files it changed, those it doesn't name itself ("Closed the open if in Tea.ini"). */
export function doneLine(m: Made): string {
  const what = whatWasDone(m), files = [...new Set(m.touched.map((f) => f.replace(/^.*[\\/]/, "").replace(/^DISABLED_/, "")))].filter((f) => !what.includes(f));
  return files.length ? t("{what} in {files}", { what, files: oxford(files, 3) }) : what;
}

/** The history with how each entry went. `health`: what a game update broke now. */
export function madeList(list: FixMade[], mods: ReadonlyMap<string, ModEntry>, health: ReadonlyMap<string, ModHealthRow>, failed: readonly FailedFix[]): Made[] {
  const newest = new Set<string>();
  return list.map((m) => {
    const mod = mods.get(m.modId);
    const said = failed.find((f) => f.entry === m.id);
    // only the last one that still stands can be why a mod is still broken
    const last = forUpdate(m) && !m.undone && !newest.has(m.modId);
    if (last) newest.add(m.modId);
    const status = health.get(m.modId)?.status;
    const outcome: Outcome = m.undone ? "undone" : said || m.vote === false ? "wrong" : !m.backup ? "nothing" : last && (status === "broken" || status === "unfixable") ? "still" : "worked";
    const noUndo: NoUndo | undefined = !m.backup ? undefined : m.gone ? "gone" : !mod ? "removed" : m.moved ? "moved" : m.at < (mod.installedAt || 0) ? "updated" : undefined;
    return { ...m, mod, name: mod?.name ?? m.name, outcome, failed: said, noUndo };
  });
}

/** What the player said about it: it works, or it doesn't. Null: nothing yet. (`failed` alone is from before answers were kept.) */
export const saidOf = (m: Made): boolean | null => (m.failed ? false : m.vote ?? null);
export const canUndo = (m: Made) => !!m.backup && !m.noUndo && !m.undone;
export const canRedo = (m: Made) => m.undone && !!m.redo && !m.noUndo;
/** Said about the files the mod has now, so not once it was updated or removed. */
export const canSay = (m: Made) => m.noUndo !== "updated" && m.noUndo !== "removed";

/** These entries and the later fixes that have to go with them, newest first: a later fix of the same file sits on top, and
 *  putting the older file back would take half of it out. */
export function undoChain(picked: readonly Made[], all: readonly Made[]): Made[] {
  const take = new Map(picked.filter(canUndo).map((m) => [m.id, m]));
  // oldest first, so what a later one brings in counts for the ones after it
  for (const m of [...all].reverse()) {
    if (take.has(m.id) || !canUndo(m)) continue;
    const under = [...take.values()].some((x) => x.modId === m.modId && (x.at < m.at || (x.at === m.at && x.id < m.id)) && x.touched.some((f) => m.touched.includes(f)));
    if (under) take.set(m.id, m);
  }
  return all.filter((m) => take.has(m.id));
}

/** One part of the list: some days, or a run over several mods. */
export interface Part { key: string; title: string; at: number; list: Made[]; run: boolean }

/** `runs`: the backups of each run over several mods. `day`: the heading for a time. */
export function partsOf(list: readonly Made[], runs: readonly string[][], day: (secs: number) => string): Part[] {
  const runOf = new Map(runs.flatMap((ids, i) => ids.map((id) => [id, i] as const)));
  const size = new Map<number, number>();
  for (const m of list) { const r = m.backup ? runOf.get(m.backup) : undefined; if (r !== undefined) size.set(r, (size.get(r) ?? 0) + 1); }
  const parts: Part[] = [];
  const byRun = new Map<number, Part>();
  for (const m of list) {
    const r = m.backup ? runOf.get(m.backup) : undefined;
    if (r !== undefined && (size.get(r) ?? 0) > 1) {
      const have = byRun.get(r);
      if (have) { have.list.push(m); continue; }
      const mods = new Set(list.filter((x) => x.backup && runOf.get(x.backup) === r).map((x) => x.modId)).size;
      const part: Part = { key: `run:${runs[r]![0]}`, title: mods > 1 ? tn(mods, "{n} mod in one go", "{n} mods in one go") : t("{name}, in one go", { name: m.name }), at: m.at, list: [m], run: true };
      byRun.set(r, part);
      parts.push(part);
      continue;
    }
    const title = day(m.at), open = parts[parts.length - 1];
    if (open && !open.run && open.title === title) open.list.push(m);
    else parts.push({ key: `day:${m.id}`, title, at: m.at, list: [m], run: false });
  }
  return parts;
}

/** The entries under a view's search. */
export const madeText = (m: Made): string[] => [m.name, m.mod?.character ?? "", whatWasDone(m), m.tool];
