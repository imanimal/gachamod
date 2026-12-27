// Undo and redo for mod operations (turn on/off, remove, move to a group, load order, profile switch).
// Every operation that changes the library goes through `record`, which offers Undo in a toast, or records it quietly
// for Ctrl+Z and the title bar's list when the control used still shows the change. Using Undo runs the inverse and
// turns the toast into Redo. Ctrl+Z undoes, Ctrl+Y and Ctrl+Shift+Z redo (not while typing in a field,
// where the keys keep their usual meaning). The list lives for the session; removed mods also stay in Recently
// removed (the trash) for days, so a removal can be put back after a restart too. An operation can name the place
// where it's changed back later (lib/where.ts): its Undo toast ends with a link there, for once the toast is gone.
import { useEffect, useState } from "react";
import { dismissToast, retoast, toast, type ToastAction } from "../ui/toast";
import { pressNow, stillOn, type Job } from "./clickWait";
import { t, tb } from "./i18n";
import type { Place } from "./where";

export interface Op {
  /** Past tense, sentence case: "Turned off 3 mods". The title bar's undo list shows it. */
  label: string;
  /** What the toast says when the label names things: "Turned off the mod" for "Turned off Beach Walk".
   *  Toasts never list names; the undo list keeps them. A label that names things needs one even when recorded
   *  quietly, since undoing and redoing toast `brief ?? label` ("Undone: turned off the mod."). */
  brief?: string;
  /** The words open with a name ("Build notes turned on 3 mods"), so "Undone: ..." keeps their capital. */
  named?: boolean;
  /** Where to change it back later (lib/where.ts): the Undo toast links to it. The Redo toast doesn't. */
  place?: Place;
  undo: () => Promise<unknown>;
  redo: () => Promise<unknown>;
  at: number;
}
/** "gone": undone, then a new change was made, so it can no longer be redone; or its undo can't work any more (Gone). */
export interface Entry extends Op { id: number; state: "done" | "undone" | "gone" }

/** Thrown by an undo that can never work (the files are gone for good). Its message is the whole toast, and the step
 *  leaves the list, so the ones before it can still be undone. */
export class Gone extends Error {}

let seq = 1;
const past: Entry[] = [];
const future: Entry[] = [];
const log: Entry[] = []; // everything this session, newest first, for the History panel
const subs = new Set<() => void>();
let running = false;
/** What was pressed for the step that runs, which shows it's still on it when another is asked for meanwhile. */
let runningFor: Job | null = null;
const changed = () => subs.forEach((f) => f());
const nothing = async () => {};
/** An entry that can't be undone or redone any more lets go of what its steps hold (whole preview images, say). */
function retire(e: Entry | undefined) { if (e) e.undo = e.redo = nothing; }

function errText(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return tb(String((e as { message: unknown }).message));
  return tb(String(e));
}

/** Record a finished operation and offer Undo in a toast. `quiet` records it for Ctrl+Z and the title bar's undo list
 *  without a toast: use it when the control the user just used still shows the new state and one more click puts it
 *  back (a switch, a segmented choice, a follow button). The toast is for changes that reach past what's on screen:
 *  a mod that vanishes, other mods turned off, files moved. Quiet or not, Undo and Redo toast `brief ?? label`, so a
 *  label that names things needs a `brief`. */
export function record(op: Omit<Op, "at">, quiet = false): Entry {
  const e: Entry = { ...op, at: Date.now(), id: seq++, state: "done" };
  past.push(e);
  if (past.length > 100) retire(past.shift());
  // a new change ends the redo chain: those entries stay in the list, marked gone
  for (const f of future) {
    f.state = "gone";
    retire(f);
    // its toast still offers Redo, which would do nothing now
    const id = toastOf.get(f.id);
    if (id) { dismissToast(id); toastOf.delete(f.id); }
  }
  future.length = 0;
  log.unshift(e);
  // an entry that leaves the list takes its toast link with it
  if (log.length > 200) {
    const gone = log.pop();
    if (gone) { toastOf.delete(gone.id); if (!past.includes(gone) && !future.includes(gone)) retire(gone); }
  }
  changed();
  if (!quiet) offerUndo(e);
  return e;
}

/** An undo or redo as a toast's button runs it: one that didn't work leaves the button there. */
export const worked = (step: Promise<boolean>): Promise<void | false> => step.then((ok) => (ok ? undefined : false));

// each entry's toast, so undoing from the keyboard or the title bar turns that same toast into Redo
const toastOf = new Map<number, number>();
/** Tie a quietly recorded entry to the toast that offers its Undo (one with other buttons too, like a fix run's View
 *  mod), so undoing it from anywhere turns that toast into Redo. */
export function linkToast(e: Entry, id: number) { toastOf.set(e.id, id); }
/** Offer Undo for a quietly recorded entry in a toast with words of its own. Undone from anywhere, it turns into Redo. */
export function toastUndo(e: Entry, text: string, more?: ToastAction): number {
  const id: number = toast(text, false, { label: t("Undo"), run: () => worked(undo(e, id)) }, more);
  linkToast(e, id);
  return id;
}
function show(e: Entry, text: string, label: "Undo" | "Redo", toastId?: number) {
  let id = toastId ?? toastOf.get(e.id) ?? 0;
  const action = { label: label === "Undo" ? t("Undo") : t("Redo"), run: () => worked(label === "Undo" ? undo(e, id) : redo(e, id)) };
  // where to change it back later goes with Undo; once undone, the change is gone and so is the link
  const place = label === "Undo" ? e.place : undefined;
  // the toast's other buttons (View mod, a second Undo) belong to what it said before, so they go
  if (!id || !retoast(id, text, action, false, null, place)) id = toast(text, false, action, undefined, { place });
  toastOf.set(e.id, id);
}
function offerUndo(e: Entry, toastId?: number) { show(e, t("{label}.", { label: e.brief ?? e.label }), "Undo", toastId); }
// "Turned off 3 mods" reads "Undone: turned off 3 mods", but a label that opens with a name ("Beach Walk Camellya: Kept
// ...") keeps its capitals: only a plain first word followed by a lowercase word is lowered.
function lowerFirst(label: string): string {
  const [first = "", second = ""] = label.split(" ");
  if (!/^\p{Lu}\p{Ll}+$/u.test(first) || /^\p{Lu}/u.test(second)) return label;
  return label.charAt(0).toLowerCase() + label.slice(1);
}
function offerRedo(e: Entry, toastId?: number) { show(e, t("Undone: {label}.", { label: e.named ? e.brief ?? e.label : lowerFirst(e.brief ?? e.label) }), "Redo", toastId); }

/** Undo the newest operation, or the one given (it must be the newest still done). */
export async function undo(target?: Entry, toastId?: number): Promise<boolean> {
  if (running) { stillOn(runningFor); return false; }
  const e = target ?? past[past.length - 1];
  if (!e || e.state !== "done" || !past.includes(e)) return false;
  // undoing an older one first undoes what came after it, so the inverse runs on the state it expects
  while (past.length && past[past.length - 1] !== e) { const later = past[past.length - 1]; if (!(await undoOne(later))) return false; }
  const ok = await undoOne(e);
  if (ok) offerRedo(e, toastId);
  return ok;
}
async function undoOne(e: Entry): Promise<boolean> {
  running = true;
  runningFor = pressNow();
  try {
    await e.undo();
    past.splice(past.indexOf(e), 1);
    e.state = "undone";
    future.push(e);
    return true;
  } catch (err) {
    if (err instanceof Gone) {
      past.splice(past.indexOf(e), 1);
      e.state = "gone";
      retire(e);
      const id = toastOf.get(e.id);
      if (id) { dismissToast(id); toastOf.delete(e.id); }
    }
    toast(err instanceof Gone ? err.message : t("Couldn't undo. {error}", { error: errText(err) }), true);
    return false;
  }
  finally { running = false; changed(); }
}

export async function redo(target?: Entry, toastId?: number): Promise<boolean> {
  if (running) { stillOn(runningFor); return false; }
  const e = target ?? future[future.length - 1];
  if (!e || e.state !== "undone" || !future.includes(e)) return false;
  while (future.length && future[future.length - 1] !== e) { const later = future[future.length - 1]; if (!(await redoOne(later))) return false; }
  const ok = await redoOne(e);
  if (ok) offerUndo(e, toastId);
  return ok;
}
async function redoOne(e: Entry): Promise<boolean> {
  running = true;
  runningFor = pressNow();
  try {
    await e.redo();
    future.splice(future.indexOf(e), 1);
    e.state = "done";
    past.push(e);
    return true;
  } catch (err) { toast(t("Couldn't redo. {error}", { error: errText(err) }), true); return false; }
  finally { running = false; changed(); }
}

export const canUndo = () => past.length > 0;
export const canRedo = () => future.length > 0;
export const entries = () => log.slice();

/** Re-render on history changes. */
export function useHistory(): { entries: Entry[]; canUndo: boolean; canRedo: boolean } {
  const [, tick] = useState(0);
  useEffect(() => { const f = () => tick((n) => n + 1); subs.add(f); return () => { subs.delete(f); }; }, []);
  return { entries: log.slice(), canUndo: past.length > 0, canRedo: future.length > 0 };
}

/** Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z, everywhere but text fields. */
export function installUndoKeys(): () => void {
  const h = (ev: KeyboardEvent) => {
    if (!(ev.ctrlKey || ev.metaKey) || ev.altKey) return;
    const el = ev.target as HTMLElement | null;
    if (el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName)) && (el as HTMLInputElement).type !== "checkbox") return;
    const k = ev.key.toLowerCase();
    // the keys have no button to grey out, so nothing to do is said
    if (k === "z" && !ev.shiftKey) { ev.preventDefault(); if (running || canUndo()) void undo(); else toast(t("Nothing to undo"), "info"); }
    else if (k === "y" || (k === "z" && ev.shiftKey)) { ev.preventDefault(); if (running || canRedo()) void redo(); else toast(t("Nothing to redo"), "info"); }
  };
  window.addEventListener("keydown", h);
  return () => window.removeEventListener("keydown", h);
}
