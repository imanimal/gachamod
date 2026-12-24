// Reads that run one at a time. A call while one runs asks for exactly one more after it, so a burst of change events
// costs two reads at most, and the last read always starts after the last event (never a stale answer).
// Owner: LIBRARY area.
import { joins } from "./activity";

/** `run`, one at a time. Calls that come while it runs share one more run after it. */
export function oneAtATime(run: () => Promise<void>): () => Promise<void> {
  let running: Promise<void> | null = null;
  let next: Promise<void> | null = null;
  const call = (): Promise<void> => {
    if (next) return joins(next);
    if (running) {
      const after = () => { next = null; return call(); };
      next = running.then(after, after);
      return joins(next);
    }
    running = run().finally(() => { running = null; });
    return running;
  };
  return call;
}

/** oneAtATime for each key on its own (one read per game). */
export function oneAtATimeBy<K>(run: (key: K) => Promise<void>): (key: K) => Promise<void> {
  const each = new Map<K, () => Promise<void>>();
  return (key) => {
    let f = each.get(key);
    if (!f) { f = oneAtATime(() => run(key)); each.set(key, f); }
    return f();
  };
}
