// Which problems are new: broken parts of mods that are on, conflicts between mods that are on, and mods a game update broke
// that need a fixer or their author, for the current game, that haven't been looked at yet. While To fix has one of them, the
// number on Mods is red (fixes/found.ts). Warnings are never new. fixes/ProblemsNow.tsx and the panels each report the
// part they loaded, as one key per problem, conflict or broken mod. Opening the Problems tab marks all of it as seen,
// and a mod's details mark what is about that mod. Also the actions the problem lists share. Owner: MODTOOLS area.
import { useSyncExternalStore } from "react";
import { backups, library, modtools, type ConflictGroup, type GameId } from "../../lib/api";
import { oxford } from "../../lib/notes";
import { jsonPref } from "../../lib/prefs";
import { currentGame, currentRoute, emitApp } from "../../lib/store";
import { record } from "../../lib/history";
import { t, tb, tn } from "../../lib/i18n";
import type { Card } from "../fixes/cards";
import { flips } from "../library/data";

type Part = "conflicts" | "problems" | "fixes";
const parts: Record<Part, string[]> = { conflicts: [], problems: [], fixes: [] };
const allKeys = () => [...parts.conflicts, ...parts.problems, ...parts.fixes];
let forGame: GameId | null = null;
/** The parts that were reported for this game. Of the others nobody knows yet what is gone. */
const told = new Set<Part>();
const partOf = (key: string): Part => (key.startsWith("c|") ? "conflicts" : key.startsWith("p|") ? "problems" : "fixes");
/** Keys already looked at, per game. The name is from when the count was on Tools. */
const seenPref = jsonPref<Record<string, string[]>>("tools.seen", {});

/** One conflict's key: the mods in it. */
export const conflictKey = (g: ConflictGroup) => `c|${g.mods.map((m) => m.modId).sort().join("+")}`;
/** One problem's key. `id` is what tells it from the mod's other problems. */
export const problemSeenKey = (modId: string, id: string) => `p|${modId}|${id}`;
/** A mod a game update broke. */
export const fixSeenKey = (modId: string) => `f|${modId}`;

let fresh: readonly string[] = [];
const subs = new Set<() => void>();
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
/** The keys of the current game's new broken things. */
export const useNewProblems = () => useSyncExternalStore(subscribe, () => fresh);
/** Is a key about this mod? */
const isAbout = (key: string, modId: string) => (key.startsWith("c|") ? key.slice(2).split("+").includes(modId) : key.split("|")[1] === modId);
/** Does a card of Mods › Problems have one of the new things? */
export const hasNew = (c: Card, keys: readonly string[]): boolean =>
  c.type === "conflict" ? keys.includes(conflictKey(c.group)) : c.type === "mod" && keys.some((k) => !k.startsWith("c|") && isAbout(k, c.modId));

function show() {
  if (!forGame) return;
  const seen = new Set(seenPref.get()[forGame] ?? []);
  const now = allKeys().filter((k) => !seen.has(k));
  if (now.join("\n") !== fresh.join("\n")) { fresh = now; subs.forEach((f) => f()); }
}

/** Save what has been looked at. Keys of things that are gone are dropped, so one that comes back counts again. */
function markSeen(game: GameId, pick: (key: string) => boolean) {
  if (forGame !== game) return;
  const now = allKeys();
  const before = seenPref.get()[game] ?? [];
  const next = [...before.filter((k) => !told.has(partOf(k))), ...now.filter((k) => before.includes(k) || pick(k))];
  if (next.length === before.length && next.every((k) => before.includes(k))) return;
  void seenPref.set({ ...seenPref.get(), [game]: next }).then(show);
}

/** Mods' Problems tab is showing. It lists everything there is, so all of it has been seen. */
export const markProblemsSeen = (game: GameId) => markSeen(game, () => true);
/** A mod's details are open: its problems, conflicts and game update breakage have been seen. */
export const markModSeen = (game: GameId, modId: string) =>
  markSeen(game, (k) => isAbout(k, modId));

/** Report one part of what is wrong. Results for a game that is no longer current are ignored. */
export function setProblemsCount(game: GameId, part: Part, keys: string[]) {
  if (currentGame()?.id !== game) return;
  if (forGame !== game) { parts.conflicts = []; parts.problems = []; parts.fixes = []; told.clear(); forGame = game; }
  parts[part] = keys;
  told.add(part);
  void seenPref.ready.then(() => {
    if (forGame !== game) return;
    const r = currentRoute();
    // looking at it right now
    if (r.view === "library" && r.tab === "problems") markProblemsSeen(game);
    else if ("modId" in r && typeof r.modId === "string") markModSeen(game, r.modId);
    show();
  });
}

/** Turn mods off with Undo. Returns once they are off. */
export async function turnOff(game: GameId, ids: string[], names: string[]) {
  if (!ids.length) return;
  const refresh = () => emitApp({ type: "library-refresh", game });
  const { undo, redo } = flips(game, await library.setEnabled(game, ids, false));
  refresh();
  const label = names.length === 1 ? t("Turned off {name}", { name: names[0]! }) : tn(names.length, "Turned off {n} mod", "Turned off {n} mods");
  record({ label, brief: names.length === 1 ? t("Turned off the other mod") : undefined, undo: () => undo().then(refresh), redo: () => redo().then(refresh) });
}

/** Ignore the conflict between these mods (nothing in them changes), or stop ignoring it. With Undo. */
export async function ignoreConflict(game: GameId, ids: string[], names: string[], on = true) {
  const set = async (v: boolean) => { await modtools.ignoreConflict(game, ids, v); emitApp({ type: "library-refresh", game }); };
  await set(on);
  record({
    label: on ? t("Ignored the conflict between {names}", { names: oxford(names) }) : t("Stopped ignoring {names}", { names: oxford(names) }),
    brief: on ? t("Ignored the conflict") : t("Showing the conflict again"),
    undo: () => set(!on), redo: () => set(on),
  });
}

/** Ignore several conflicts at once (each is the ids of its mods), as one Undo step. */
export async function ignoreConflicts(game: GameId, groups: string[][]) {
  if (!groups.length) return;
  const set = async (v: boolean) => {
    await modtools.ignoreConflicts(game, groups, v);
    emitApp({ type: "library-refresh", game });
  };
  await set(true);
  record({
    label: tn(groups.length, "Ignored {n} conflict", "Ignored {n} conflicts"),
    brief: t("Ignored the conflicts"),
    undo: () => set(false), redo: () => set(true),
  });
}

/** Take the shared parts out of one mod, so the other mods show them. With Undo (the backup puts them back). */
export async function dropShared(game: GameId, id: string, hashes: string[]) {
  let backup = await modtools.dropShared(game, id, hashes);
  emitApp({ type: "library-refresh", game });
  const flip = async () => { backup = await backups.restore(backup.id); emitApp({ type: "library-refresh", game }); };
  record({ label: tb(backup.label), brief: t("Took the shared parts out of the mod"), undo: flip, redo: flip });
}

/** A file name Windows accepts ("Ellen: skins?" -> "Ellen skins"). */
export function fileName(s: string): string {
  const clean = s.replace(/[<>:"/\\|?*\u0000-\u001f]+/g, " ").replace(/\s+/g, " ").trim().replace(/[. ]+$/, "");
  return clean || "mods";
}
