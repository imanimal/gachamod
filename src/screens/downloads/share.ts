// How far the downloads are together, for the line under Downloads in the sidebar and the fill of the Downloads tab in the
// menu over the game (ShareBar.tsx). A batch is what is queued from the first download on until nothing runs or waits.
// Owner: ONLINE area.
import { useSyncExternalStore } from "react";
import type { QueueItem } from "../../lib/api";
import { getQueue, subscribeQueue } from "../browse/useQueue";

interface Row { state: QueueItem["state"] | "paused"; part: number; bytes: number }
export interface Batch {
  rows: Map<number, Row>;
  /** What the rows add up to, which falls when more is queued. */
  raw: number;
  /** What shows: never falls. */
  value: number;
  failed: boolean;
  /** Nothing runs or waits any more. */
  over: boolean;
}

/** The download itself is this much of a row, unpacking and installing the rest. */
const GOT = .9;
const stateOf = (i: QueueItem): Row["state"] => (i.paused ? "paused" : i.state);
const runs = (s: Row["state"]) => s === "waiting" || s === "downloading" || s === "installing";
/** Failed and cancelled rows bring nothing more: the rest is the whole. Paused ones come back later. */
const out = (s: Row["state"]) => s === "failed" || s === "cancelled" || s === "paused";

function partOf(i: QueueItem): number {
  if (i.state === "waiting") return i.archive ? GOT : 0;
  if (i.state === "downloading") return i.total ? GOT * Math.min(1, i.received / i.total) : 0;
  if (i.state === "installing") {
    const from = i.req.localPath ? 0 : GOT, p = i.progress;
    return from + (.99 - from) * (p && p.total > 0 ? Math.min(1, p.done / p.total) : 0);
  }
  // a choice to make waits for the user, not for the queue
  return out(i.state) ? 0 : 1;
}

/** Rows count by their size; one of unknown size counts like the others do on average. */
function total(rows: Iterable<Row>): number | null {
  const list = [...rows].filter((r) => !out(r.state));
  const known = list.filter((r) => r.bytes > 0);
  const usual = known.length ? known.reduce((a, r) => a + r.bytes, 0) / known.length : 1;
  const all = list.reduce((a, r) => a + (r.bytes || usual), 0);
  return all ? list.reduce((a, r) => a + (r.bytes || usual) * r.part, 0) / all : null;
}

/** The batch after the queue changed: the same object when it's over and nothing new started, null when there is none. */
export function step(was: Batch | null, items: QueueItem[]): Batch | null {
  const over = !items.some((i) => runs(stateOf(i)));
  const before = was?.over ? null : was;
  if (!before && over) return was;
  const rows = new Map<number, Row>();
  // cleared from the list, a finished row still counts
  for (const [id, r] of before?.rows ?? []) if (r.state === "done") rows.set(id, r);
  for (const i of items) {
    const old = before?.rows.get(i.id);
    if (!old && !runs(stateOf(i))) continue;
    // unpacking and putting in place each count from nothing: a row only goes back when it starts over
    const part = old && (runs(old.state) || old.state === "paused") ? Math.max(old.part, partOf(i)) : partOf(i);
    rows.set(i.id, { state: stateOf(i), part, bytes: (i.state === "downloading" && i.total) || i.req.size || old?.bytes || 0 });
  }
  const failed = [...rows.values()].some((r) => r.state === "failed");
  const now = total(rows.values());
  // everything was cancelled
  if (over && now === null && !failed) return null;
  const raw = now ?? before?.raw ?? 0;
  // with more queued the rest of the way is longer, so what shows goes on from where it is, only slower
  const value = !before ? raw : raw > before.raw ? before.value + (1 - before.value) * (raw - before.raw) / (1 - before.raw) : before.value;
  return { rows, raw, value, failed, over };
}

export interface Share {
  /** Counts up, so each batch starts with a bar of its own. */
  batch: number;
  /** Whole percent, 100 only once all of it is done. */
  pct: number;
  failed: boolean;
  /** All done: it goes in a moment. */
  over: boolean;
}

/** How long it stays once the last one is done. shell.css and overlay.css (.dl-share[data-over]) fade it out before that. */
const STAY_MS = 1100;

let batch: Batch | null = null, batches = 0;
let share: Share | null = null;
let stop: (() => void) | null = null;
let leave: ReturnType<typeof setTimeout> | undefined;
const subs = new Set<() => void>();

function show(next: Share | null) {
  if (next?.batch === share?.batch && next?.pct === share?.pct && next?.failed === share?.failed && next?.over === share?.over) return;
  share = next;
  subs.forEach((f) => f());
}

function read() {
  const next = step(batch, getQueue().items);
  if (next === batch) return;
  clearTimeout(leave);
  if (!batch || batch.over) batches++;
  batch = next;
  if (next?.over) leave = setTimeout(() => { batch = null; show(null); }, STAY_MS);
  // 100 is for the end; .57 * 100 is a hair under 57
  show(next && { batch: batches, pct: Math.min(next.over ? 100 : 99, Math.floor(next.value * 100 + 1e-6)), failed: next.failed, over: next.over });
}

function subscribe(f: () => void): () => void {
  subs.add(f);
  if (!stop) { stop = subscribeQueue(read); read(); }
  return () => {
    subs.delete(f);
    if (!subs.size && stop) { stop(); stop = null; }
  };
}

/** How far the downloads running now are together, or null while there are none. It changes once a percent. */
export const useDownloadShare = () => useSyncExternalStore(subscribe, () => share);
