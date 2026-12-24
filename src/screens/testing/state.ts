// Whether the Testing page is open (Testing.tsx draws it), so Help, the command palette and the console can open it
// without loading it, and the checklist's results. Owner: SYSTEM area (testing).
import { useSyncExternalStore } from "react";

let open = false;
const subs = new Set<() => void>();
const set = (v: boolean) => { open = v; subs.forEach((f) => f()); };

export function openTesting() { set(true); }
export function closeTesting() { set(false); }
export const useTestingOpen = () => useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => open);

// ── the results: one file, shared by gachamod and the sandbox copies it opened ──

export type Result = "pass" | "fail" | "skip";
export interface Mark { r?: Result; note?: string; at: number }
/** `cleared`: when Clear results was pressed last. Marks from before it stay gone, also the ones on a page that was
 *  open in another copy. */
export interface Saved { v: 1; results: Record<string, Mark>; cleared?: number }

export const asSaved = (v: unknown): Saved => {
  const s = v as Partial<Saved> | null;
  return s && typeof s === "object" && s.results && typeof s.results === "object"
    ? { v: 1, results: s.results, ...(typeof s.cleared === "number" ? { cleared: s.cleared } : {}) } : { v: 1, results: {} };
};

/** Both sets of results, each check the way it was marked last. */
export function mergeResults(a: Saved, b: Saved): Saved {
  const cleared = Math.max(a.cleared ?? 0, b.cleared ?? 0);
  const results: Record<string, Mark> = {};
  for (const s of [a, b]) {
    for (const [id, m] of Object.entries(s.results)) if ((m.at ?? 0) >= Math.max(cleared, results[id]?.at ?? 0)) results[id] = m;
  }
  return { v: 1, results, ...(cleared ? { cleared } : {}) };
}
