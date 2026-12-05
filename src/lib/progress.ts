// How far each long backend command is, from its `work-progress` events (gacha-core progress.rs), for the tinted
// fill on the button or row that started it (kit `Fill`, `Button progress`). Keyed by the command's name; a value
// only counts while a call of that command runs, so a late event never leaves a fill behind. Owner: SHELL area.
import { useSyncExternalStore } from "react";

const running = new Map<string, number>();
const values = new Map<string, number>();
const subs = new Set<() => void>();
const changed = () => subs.forEach((f) => f());

/** A call of `cmd` started (lib/tauri.ts `call`). */
export function callStarted(cmd: string) {
  running.set(cmd, (running.get(cmd) ?? 0) + 1);
}

/** A call of `cmd` ended. The last one clears its fill. */
export function callEnded(cmd: string) {
  const n = (running.get(cmd) ?? 1) - 1;
  if (n > 0) { running.set(cmd, n); return; }
  running.delete(cmd);
  if (values.delete(cmd)) changed();
}

/** A `work-progress` event, or the demo backend's stand-in. */
export function noteProgress(key: string, value: number) {
  if (!running.has(key) || !Number.isFinite(value)) return;
  const v = Math.max(0, Math.min(1, value));
  if (values.get(key) === v) return;
  values.set(key, v);
  changed();
}

/** A job the window runs itself (a loop of web requests): its steps fill `useProgress(key)` like a backend command's
 *  do. Call `end` when it stops, however it stops. */
export function localJob(key: string): { step: (done: number, total: number) => void; end: () => void } {
  callStarted(key);
  let ended = false;
  return {
    step: (done, total) => { if (!ended && total > 0) noteProgress(key, done / total); },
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

export function progressOf(cmd: string | readonly string[] | null | false | undefined): number | null {
  if (!cmd) return null;
  if (typeof cmd === "string") return values.get(cmd) ?? null;
  for (const c of cmd) { const v = values.get(c); if (v !== undefined) return v; }
  return null;
}
