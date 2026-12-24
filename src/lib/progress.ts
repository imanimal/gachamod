// How far each long backend command is, from its `work-progress` events (gacha-core progress.rs), for the tinted
// fill on the button or row that started it (kit `Fill`, `Button progress`). Keyed by the command's name; a value
// only counts while a call of that command runs, so a late event never leaves a fill behind. Owner: SHELL area.
import { useSyncExternalStore } from "react";

const running = new Map<string, number>();
/** How far each running command said it is, and what the screen shows of it. A scan says so once a mod, hundreds of times
 *  a second on a big library, and every screen with a Rescan button drew itself again each time: what shows moves ten
 *  times a second at most, and the fill glides between (kit.css). */
const values = new Map<string, number>();
const showing = new Map<string, number>();
/** What it counts, when it counts things a player knows (mods, files): 12 of 24. */
export interface Steps { done: number; total: number }
const counts = new Map<string, Steps>();
export const STEP_MS = 100;
let shownAt = -Infinity, timer: ReturnType<typeof setTimeout> | undefined;
const subs = new Set<() => void>();
function show() {
  clearTimeout(timer);
  timer = undefined;
  shownAt = performance.now();
  showing.clear();
  for (const [k, v] of values) showing.set(k, v);
  subs.forEach((f) => f());
}

/** A call of `cmd` started (lib/tauri.ts `call`). */
export function callStarted(cmd: string) {
  running.set(cmd, (running.get(cmd) ?? 0) + 1);
}

/** A call of `cmd` ended. The last one clears its fill. */
export function callEnded(cmd: string) {
  const n = (running.get(cmd) ?? 1) - 1;
  if (n > 0) { running.set(cmd, n); return; }
  running.delete(cmd);
  counts.delete(cmd);
  if (values.delete(cmd)) show();
}

/** A `work-progress` event, or the demo backend's stand-in. `done` of `total`: the things it counts. Without them the
 *  part it's at now counts nothing, and the numbers of the part before it go. */
export function noteProgress(key: string, value: number, done?: number | null, total?: number | null) {
  if (!running.has(key) || !Number.isFinite(value)) return;
  const v = Math.max(0, Math.min(1, value));
  if (total) counts.set(key, { done: Math.min(done ?? 0, total), total }); else counts.delete(key);
  if (values.get(key) === v) return;
  values.set(key, v);
  const wait = STEP_MS - (performance.now() - shownAt);
  if (wait <= 0 || !showing.has(key)) show(); else timer ??= setTimeout(show, wait);
}

/** A job the window runs itself (a loop of web requests): its steps fill `useProgress(key)` like a backend command's
 *  do. Call `end` when it stops, however it stops. */
export function localJob(key: string): { step: (done: number, total: number) => void; end: () => void } {
  callStarted(key);
  let ended = false;
  return {
    step: (done, total) => { if (!ended && total > 0) noteProgress(key, done / total, done, total); },
    end: () => { if (!ended) { ended = true; callEnded(key); } },
  };
}

/** How far the running `cmd` is (0..1), or null while it isn't running or hasn't said. Several commands: the first
 *  that has a value. */
export function useProgress(cmd: string | readonly string[] | null | false | undefined): number | null {
  return useSyncExternalStore(
    (f) => { subs.add(f); return () => { subs.delete(f); }; },
    () => progressOf(cmd),
  );
}

/** What the running `cmd` has counted, or null while it hasn't. */
export const stepsOf = (cmd: string): Steps | null => counts.get(cmd) ?? null;

export function progressOf(cmd: string | readonly string[] | null | false | undefined): number | null {
  if (!cmd) return null;
  if (typeof cmd === "string") return showing.get(cmd) ?? null;
  for (const c of cmd) { const v = showing.get(c); if (v !== undefined) return v; }
  return null;
}
