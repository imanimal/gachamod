// What the buttons in Mods > Problems do, for one card or many: fix, try, ignore, show again, turn off and wait, undo and
// make again. A run over several cards is one Undo step and one message, and History can undo it as one too. Owner: FIXES
// area.
import { backups, errorText, library, modKeys, modtools, type Backup, type ClashKey, type GameId, type ModBackup, type ModProblems, type Problem } from "../../lib/api";
import { fixMods, healthNow, noteFix, recordFixes, reloadHealth, runUpdates, skippedLine, stillBroken, viewMade, type AskFixers } from "../../lib/fixes";
import { holdMods, holdsNow, releaseMods } from "../../lib/holds";
import { linkToast, record, undo, worked } from "../../lib/history";
import { stops, t, tb, tn } from "../../lib/i18n";
import { emitApp } from "../../lib/store";
import { keysChanged, recordBackups } from "../../ui/KeyEditor";
import { toast, type ToastAction } from "../../ui/toast";
import { keysOnlyOnScreen } from "../library/actions";
import { flips, publish } from "../library/data";
import { problemsPlace } from "../library/problemsPlace";
import { excludedMods } from "../library/noAutoFix";
import { applyFix, ignoredPref, loadLint, makeFiles, modKey, noteFiles, problemKey } from "../modtools/problems";
import { jobCount, jobsOf, clashKey, type Card, type Jobs, type KeysCard, type ModCard } from "./cards";
import { clashList, conflictList, ignoredClashesPref, madeStore, noteRun } from "./data";
import { leftIn, manyFixed, oneFixed, seeLeft } from "./left";
import { canRedo, undoChain, type Made } from "./made";
import { endStep, inLine, lookingAt, setRun, setStep, type Run } from "./steps";
import { newKeys } from "./words";

const cardOf = (modId: string) => `m:${modId}`;

/** Fix or try what these cards have, as one step. One card with one thing to do says what became of it in its own words. */
export async function fixCards(game: GameId, cards: readonly Card[], how: "fix" | "try", failed: (modId: string, p: Problem) => boolean): Promise<void> {
  // read first: the button loses focus as it goes busy
  const pressed = globalThis.document?.activeElement ?? null;
  const leave = cards.length > 1 ? await excludedMods(game).catch(() => new Set<string>()) : new Set<string>();
  const jobs = jobsOf(cards, how, failed, leave);
  const left = jobCount(jobsOf(cards, how, failed)) - jobCount(jobs);
  if (!jobCount(jobs)) { toast(left ? leftLine(left) : t("Nothing there could be fixed automatically")); return; }
  await runJobs(game, jobs, how, { pressed, left });
}

/** Make fixes once more that didn't help before (a fixer gets its newest version first), started by hand on one mod or on the selected ones. */
export async function runAgain(game: GameId, cards: readonly Card[], failed: (modId: string, p: Problem) => boolean): Promise<void> {
  const pressed = globalThis.document?.activeElement ?? null;
  const leave = cards.length > 1 ? await excludedMods(game).catch(() => new Set<string>()) : new Set<string>();
  const jobs = jobsOf(cards, "again", failed, leave), left = jobCount(jobsOf(cards, "again", failed)) - jobCount(jobs);
  if (jobCount(jobs)) await runJobs(game, jobs, "try", { pressed, left });
  else if (left) toast(leftLine(left));
}

const leftLine = (n: number) => tn(n, "Left out {n} mod excluded from automatic fixes", "Left out {n} mods excluded from automatic fixes");

/** Make these fixes. `left`: mods left out before. `ask`: who answers for a fixer that never ran (the command line). */
export async function runJobs(game: GameId, jobs: Jobs, how: "fix" | "try", { pressed = null, left = 0, ask }: { pressed?: Element | null; left?: number; ask?: AskFixers } = {}): Promise<void> {
  const ids = [...new Set([...jobs.files.map((x) => x.m.modId), ...jobs.updates])], of = ids.length;
  const cards = ids.map(cardOf);
  setStep(cards, "wait");
  await inLine(async () => {
    const files = jobs.files.length, one = files + jobs.updates.length === 1;
    const say = (done: number) => { if (of > 1) setRun({ what: how, done, of }); };
    say(0);
    let ok: string[] = [], tell: (() => void) | undefined;
    try {
      if (one) {
        setStep(cards, "work");
        const did = files ? await applyFix(game, jobs.files[0]!.m, jobs.files[0]!.p.fix!) : await fixMods(game, jobs.updates, true, ask);
        if (did && (files || !["broken", "unfixable"].includes(healthNow(game).get(ids[0]!)?.status ?? ""))) { ok = ids; setStep(cards, "done"); }
        return;
      }
      // the files of each mod first: a mod whose last fix is made is done, the others wait for the update's
      const rest = new Map<string, number>();
      for (const x of jobs.files) rest.set(x.m.modId, (rest.get(x.m.modId) ?? 0) + 1);
      let now = "", done = 0;
      const over = (id: string) => { if (!id || jobs.updates.includes(id)) return; setStep([cardOf(id)], "done"); say(++done); };
      const made = await makeFiles(game, jobs.files.map(({ m, p }) => ({ m, fix: p.fix! })), (id) => {
        if (id !== now) { over(now); now = id; setStep([cardOf(id)], "work"); }
      });
      over(now);
      setStep(jobs.updates.map(cardOf), "work");
      const update = jobs.updates.length ? await runUpdates(game, jobs.updates, { byHand: of === 1, ask, pressed }).catch((e: unknown) => errorText(e)) : null;
      if (update) { setStep(jobs.updates.map(cardOf), "done"); say(of); }
      ok = [...made.taken.map((x) => x.modId), ...(typeof update === "string" ? [] : update?.fixed ?? [])];
      tell = () => report(game, how, made, update, left);
    } finally {
      emitApp({ type: "library-refresh", game });
      // the cards keep their mark until the list that no longer has them is there, and the message goes by that list too
      await loadLint(game, true);
      setRun(null);
      endStep(cards, ids.filter((id) => ok.includes(id)).map(cardOf));
      tell?.();
    }
  });
}

/** One Undo step and one message for a run over several things. */
function report(game: GameId, how: "fix" | "try", made: Awaited<ReturnType<typeof makeFiles>>, update: Awaited<ReturnType<typeof runUpdates>> | null, left: number) {
  const run = typeof update === "string" ? null : update;
  const changed: ModBackup[] = [...made.taken.map(({ modId, name, backup }) => ({ modId, name, backup })), ...(run?.undoable ?? [])];
  const still = new Set(run?.still), mods = new Set([...made.taken.map((x) => x.modId), ...(run?.fixed ?? []), ...(run?.checkError ? run.out.changed.map((c) => c.b.modId) : [])].filter((id) => !still.has(id)));
  const stillN = still.size + (run?.out.untouched ?? 0);
  // one mod with several things wrong: how many of them are done, and the way to the rest
  const only = mods.size === 1 && made.taken.every((x) => mods.has(x.modId)) && !stillN ? [...mods][0]! : null, rest = only && how === "fix" ? leftIn(game, only) : 0;
  const lines = [
    mods.size > 0 && (how === "try" ? tn(mods.size, "Tried a fix on {n} mod. Look at it in game", "Tried a fix on {n} mods. Look at them in game")
      : only ? oneFixed(made.taken.length + (run?.fixed.length ?? 0), rest) : manyFixed(game, [...mods])),
    stillN > 0 && stillBroken([...still].flatMap((id) => run!.out.changed.find((c) => c.b.modId === id)?.b.name ?? []), stillN),
    run?.checkError && t("Couldn't check the mods after: {error}", { error: run.checkError }),
    typeof update === "string" && update,
    !!run?.out.skipped.length && skippedLine(run.out.skipped),
    ...(run?.extra ?? []), ...(run?.errors ?? []),
    made.failed === 1 ? errorText(made.reason) : made.failed > 1 && t("Couldn't make {n} of the fixes. The first one failed with: {error}", { n: made.failed, error: errorText(made.reason) }),
    left > 0 && leftLine(left),
  ].filter((x): x is string => !!x);
  if (!lines.length) lines.push(t("Nothing there could be fixed automatically"));
  const bad = !mods.size;
  if (!changed.length) { toast(stops(lines), bad); return; }
  const label = how === "fix" ? ([...mods].some((id) => leftIn(game, id)) ? tn(mods.size, "Fixed problems in {n} mod", "Fixed problems in {n} mods") : tn(mods.size || stillN, "Fixed {n} mod", "Fixed {n} mods")) : tn(mods.size || stillN, "Tried a fix on {n} mod", "Tried a fix on {n} mods");
  const entry = recordFixes(game, label, undefined, changed, () => void loadLint(game, true));
  noteFiles(game, made, changed.length);
  for (const c of run?.out.changed ?? []) {
    const was = run!.before.get(c.b.modId);
    noteFix(game, c.b.modId, { key: "health", label: tb(c.b.backup.label), possible: how === "try", entry, of: changed.length, tool: was?.status === "unfixable" ? was.tool ?? undefined : undefined });
  }
  void noteRun(game, changed.map((c) => c.backup.id));
  const more: ToastAction | undefined = (only && seeLeft(game, only, rest)) || (lookingAt() === "history" ? undefined : viewMade(game));
  const id: number = toast(t("{text}. Undo puts the files back", { text: stops(lines) }), bad, { label: t("Undo"), run: () => worked(undo(entry, id)) }, more);
  linkToast(entry, id);
}

/** Make the keys at fault work only while their mod is on screen, as one step with Undo. The mods that can't are named. */
export async function gateKeys(game: GameId, c: KeysCard) {
  const loud = c.clashes.flatMap((x) => x.keys).filter((k) => !k.onScreen), can = new Set(loud.filter((k) => k.fixable).map((k) => k.modId));
  await keysOnlyOnScreen(game, c.mods.flatMap((m) => (m.mod && can.has(m.modId) ? [m.mod] : [])), [...new Set(loud.filter((k) => !can.has(k.modId)).map((k) => k.name))]);
  await clashList.read(game);
}

/** Give mods that can be on screen together the free keys found for them, as one step with Undo. The first mod keeps its key. */
export async function freeKeys(game: GameId, c: KeysCard) {
  const moves = new Map<string, ClashKey[]>();
  for (const k of c.clashes.flatMap((x) => x.keys)) if (k.moves && k.to) moves.set(k.modId, [...(moves.get(k.modId) ?? []), k]);
  const taken: Array<{ game: GameId; modId: string; backup: Backup }> = [];
  let note: string | null = null, failed: unknown = null;
  for (const [modId, list] of moves) {
    try {
      const r = await modKeys.rebindMany(game, modId, list.map((k) => ({ target: { ini: k.ini, section: k.section, field: k.field, index: k.index }, binding: k.to! })));
      keysChanged(game, modId);
      if (r.backup) { taken.push({ game, modId, backup: r.backup }); note = r.note; }
    } catch (e) { failed ??= e; }
  }
  if (failed) toast(errorText(failed), true);
  else if (taken.length) recordBackups(newKeys(c), taken, { brief: note ? stops([newKeys(c), note]) : newKeys(c) });
  if (failed && taken.length) recordBackups(tn(taken.length, "Changed the keys of {n} mod", "Changed the keys of {n} mods"), taken, { quiet: true });
  await clashList.read(game);
}

// ── set aside, and back ──

const modCards = (cards: readonly Card[]) => cards.filter((c): c is ModCard => c.type === "mod");
const refs = (list: ModCard[]) => list.map((c) => ({ id: c.modId, name: c.name }));
type Way = { undo: () => Promise<unknown>; redo: () => Promise<unknown> };

/** Set files' problems aside, or take them back out. */
function fileWay(game: GameId, list: Array<{ m: ModProblems }>, on: boolean): Way & { run: () => Promise<void> } {
  const before = ignoredPref.get(), keys = list.map(({ m }) => modKey(game, m.modId));
  const put = async (from: Record<string, string[] | undefined>) => {
    const next = { ...ignoredPref.get() };
    for (const k of keys) { const v = from[k]; if (v?.length) next[k] = v; else delete next[k]; }
    await ignoredPref.set(next);
  };
  const after: Record<string, string[]> = {};
  for (const { m } of list) {
    const k = modKey(game, m.modId), mine = m.problems.map(problemKey);
    after[k] = on ? [...new Set([...(after[k] ?? before[k] ?? []), ...mine])] : (after[k] ?? before[k] ?? []).filter((x) => !mine.includes(x));
  }
  return { run: () => put(after), undo: () => put(before), redo: () => put(after) };
}

function clashWay(game: GameId, keys: string[], on: boolean): Way & { run: () => Promise<void> } {
  const put = async (v: boolean) => {
    const now = (ignoredClashesPref.get()[game] ?? []).filter((k) => !keys.includes(k));
    const next = { ...ignoredClashesPref.get(), [game]: v ? [...now, ...keys] : now };
    if (!next[game]!.length) delete next[game];
    await ignoredClashesPref.set(next);
  };
  return { run: () => put(on), undo: () => put(!on), redo: () => put(on) };
}

function conflictWay(game: GameId, groups: string[][], on: boolean): Way & { run: () => Promise<void> } {
  const same = (ids: string[], g: { mods: Array<{ modId: string }> }) => ids.length === g.mods.length && g.mods.every((m) => ids.includes(m.modId));
  const put = async (v: boolean) => {
    await modtools.ignoreConflicts(game, groups, v);
    conflictList.change(game, (l) => l.map((g) => (groups.some((ids) => same(ids, g)) ? { ...g, ignored: v } : g)));
    emitApp({ type: "library-refresh", game });
  };
  return { run: () => put(on), undo: () => put(!on), redo: () => put(on) };
}

const step = (label: string, brief: string, ways: Array<Way | null>, place?: ReturnType<typeof problemsPlace>) => {
  const list = ways.filter((w): w is Way => !!w);
  record({ label, brief, place, undo: async () => { for (const w of [...list].reverse()) await w.undo(); }, redo: async () => { for (const w of list) await w.redo(); } });
};

/** Set these cards aside as one step: a problem in a mod's files until it changes, a game update's until the mod is
 *  updated, a conflict or a shared key until another mod joins it. Nothing in the mods changes. */
export async function ignoreCards(game: GameId, cards: readonly Card[]) {
  const mods = modCards(cards), files = mods.filter((c) => c.lint).map((c) => ({ m: c.lint! }));
  const groups = cards.flatMap((c) => (c.type === "conflict" ? [c.group.mods.map((m) => m.modId)] : [])), keys = cards.flatMap((c) => (c.type === "keys" ? c.clashes.map(clashKey) : []));
  try {
    const ways: Array<Way | null> = [];
    if (files.length) { const w = fileWay(game, files, true); await w.run(); ways.push(w); }
    const broken = mods.filter((c) => c.health);
    if (broken.length) ways.push(await holdMods(game, refs(broken), "update", false));
    if (keys.length) { const w = clashWay(game, keys, true); await w.run(); ways.push(w); }
    if (groups.length) { const w = conflictWay(game, groups, true); await w.run(); ways.push(w); }
    const one = cards.length === 1 && mods[0];
    step(one ? t("Ignored {name}'s problems", { name: one.name }) : tn(cards.length, "Ignored {n} problem", "Ignored {n} problems"),
      one ? t("Ignored the mod's problems") : tn(cards.length, "Ignored {n} problem", "Ignored {n} problems"), ways, problemsPlace("ignored", t("Ignored")));
  } catch (e) { toast(errorText(e), true); }
}

/** List these cards' problems again, as one step. A mod that Turn off and wait turned off goes back on. */
export async function showCards(game: GameId, cards: readonly Card[]) {
  const mods = modCards(cards), held = mods.filter((c) => holdsNow(game)[c.modId]);
  const files = mods.filter((c) => c.lint && holdsNow(game)[c.modId]?.kind !== "ignore").map((c) => ({ m: c.lint! }));
  const groups = cards.flatMap((c) => (c.type === "conflict" ? [c.group.mods.map((m) => m.modId)] : [])), keys = cards.flatMap((c) => (c.type === "keys" ? c.clashes.map(clashKey) : []));
  try {
    const ways: Array<Way | null> = [];
    const off = held.filter((c) => !c.on && holdsNow(game)[c.modId]?.off).map((c) => c.modId);
    if (off.length) { const ch = await library.setEnabled(game, off, true); publish(game, ch); ways.push(flips(game, ch)); }
    if (held.length) ways.push(await releaseMods(game, refs(held), false));
    if (files.length) { const w = fileWay(game, files, false); await w.run(); ways.push(w); }
    if (keys.length) { const w = clashWay(game, keys, false); await w.run(); ways.push(w); }
    if (groups.length) { const w = conflictWay(game, groups, false); await w.run(); ways.push(w); }
    const one = cards.length === 1 && mods[0];
    step(one ? t("Showing {name}'s problems again", { name: one.name }) : tn(cards.length, "Showing {n} problem again", "Showing {n} problems again"),
      one ? t("Showing the mod's problems again") : tn(cards.length, "Showing {n} problem again", "Showing {n} problems again"), ways);
  } catch (e) { toast(errorText(e), true); }
}

// ── the history ──

const madeCard = (m: Made) => `made:${m.id}`;

/** Restore these backups, a card at a time. The first one that can't be is said, the rest go on. */
async function restoreAll(list: Made[], what: Run["what"], id: (m: Made) => string | null): Promise<Array<{ back: string }>> {
  const done: Array<{ back: string }> = [];
  let failed: unknown = null;
  for (const [i, m] of list.entries()) {
    setStep([madeCard(m)], "work");
    if (list.length > 1) setRun({ what, done: i, of: list.length });
    const backup = id(m);
    if (backup) try { done.push({ back: (await backups.restore(backup)).id }); setStep([madeCard(m)], "done"); } catch (e) { failed ??= e; setStep([madeCard(m)], null); }
  }
  if (failed) toast(t("Couldn't undo. {error}", { error: errorText(failed) }), true);
  return done;
}

async function afterFiles(game: GameId) {
  emitApp({ type: "library-refresh", game });
  await Promise.all([madeStore.read(game), loadLint(game, true), reloadHealth(game, true)]);
}

/** Undo these entries (`redo`: make them again), with the later fixes of the same files. The cards show it, so nothing is
 *  said; Ctrl+Z takes it back. Whether any files were put back. */
export async function turnMade(game: GameId, picked: readonly Made[], all: readonly Made[], redo = false): Promise<boolean> {
  // a fix made again goes on top of the ones before it, so the oldest comes first
  const list = redo ? picked.filter(canRedo).reverse() : undoChain(picked, all);
  let any = false;
  if (!list.length) return any;
  setStep(list.map(madeCard), "wait");
  await inLine(async () => {
    try {
      let now = await restoreAll(list, "undo", (m) => (redo ? m.redo : m.backup));
      if (!now.length) return;
      any = true;
      const flip = async () => {
        const next: typeof now = [];
        for (const x of [...now].reverse()) next.push({ back: (await backups.restore(x.back)).id });
        now = next;
        await afterFiles(game);
      };
      const n = now.length;
      record({ label: redo ? tn(n, "Made {n} fix again", "Made {n} fixes again") : tn(n, "Took back {n} fix", "Took back {n} fixes"), undo: flip, redo: flip }, true);
    } finally {
      setRun(null);
      await afterFiles(game);
      setStep(list.map(madeCard), null);
    }
  });
  return any;
}
