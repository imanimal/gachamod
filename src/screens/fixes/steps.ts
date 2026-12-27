// How far a run over several cards in Mods > Problems is: each card's own step, and the count for the button that started it.
// Owner: FIXES area.
import { useSyncExternalStore } from "react";

/** "wait": its turn comes; "work": it's being changed now; "done": it is, until the list is read again. */
export type Step = "wait" | "work" | "done";
/** `what`: the button that started it. */
export interface Run { what: "fix" | "try" | "undo" | "ignore"; done: number; of: number }

let steps: ReadonlyMap<string, Step> = new Map();
let run: Run | null = null;
const subs = new Set<() => void>();
const sub = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
const tell = () => subs.forEach((f) => f());

/** Say where these cards are (null: nowhere any more). `id` is a card's id, or "made:<entry>" for one in History. */
export function setStep(ids: Iterable<string>, step: Step | null) {
  const next = new Map(steps);
  for (const id of ids) if (step) next.set(id, step); else next.delete(id);
  steps = next;
  tell();
}
export function setRun(r: Run | null) { run = r; tell(); }

/** How long a card says Done before it offers what is still wrong with it. */
const DONE_MS = 1200;
/** These cards' run is over: the `ok` ones say Done for a moment, so a second press doesn't start the next thing. */
export function endStep(ids: string[], ok: readonly string[]) {
  setStep(ids.filter((id) => !ok.includes(id)), null);
  setStep(ok, "done");
  setTimeout(() => setStep(ok.filter((id) => steps.get(id) === "done"), null), DONE_MS);
}

export const useStep = (id: string): Step | undefined => useSyncExternalStore(sub, () => steps.get(id));
export const useRun = (): Run | null => useSyncExternalStore(sub, () => run);
export const useSteps = (): ReadonlyMap<string, Step> => useSyncExternalStore(sub, () => steps);
export const stepNow = (id: string) => steps.get(id);

// the view of the tab on screen, so a message about a run leaves out the way to where the player is
let looking: string | null = null;
export const lookAt = (view: string | null) => { looking = view; };
export const lookingAt = () => looking;

let last: Promise<unknown> = Promise.resolve();
/** Runs come one after the other: a second press while one works waits for its turn. */
export function inLine<T>(job: () => Promise<T>): Promise<T> {
  const turn = last.then(job, job);
  last = turn.catch(() => {});
  return turn;
}
