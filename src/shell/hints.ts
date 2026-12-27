// A soft pointer on the usual way to get a mod, in place of a tour. It shows only for someone who just set gachamod up, in that
// first session: the first card's Install button has a faint outline until the first install. Nothing is blocked and nothing pops
// up. The sidebar has none: Browse and Downloads looked faintly selected until 2026-12-26 (owner: "remove the darkening of the
// Browse button").
// Owner: SHELL area.
import { useSyncExternalStore } from "react";
import { jsonPref } from "../lib/prefs";

export type HintId = "install";

const donePref = jsonPref<HintId[]>("hints.done", []);

// set when this session left the first start (screens/first/state.ts); a later start shows no hints
let fresh = false;
const subs = new Set<() => void>();
export function startHints() {
  if (fresh) return;
  fresh = true;
  subs.forEach((f) => f());
}
const useFresh = () => useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => fresh);

/** True while the hint should show (first session, step not done yet). The caller adds its own condition. */
export function useHint(id: HintId): boolean {
  const isFresh = useFresh();
  const done = donePref.use();
  return isFresh && !done.includes(id);
}

/** The step was done: its hint never shows again. */
export function doneHint(id: HintId) {
  if (!fresh) return;
  void donePref.ready.then(() => {
    const done = donePref.get();
    if (!done.includes(id)) void donePref.set([...done, id]).catch(() => {});
  });
}

/** The class that marks a hinted button, or "" (for className lists). */
export const hintClass = (show: boolean) => (show ? " hint-ring" : "");
