// What the download queue is doing with one GameBanana mod, for its Browse card and for a Mods card's update: the
// shared queue store (useQueue.ts), and the event that opens the variant picker (OnlineOverlays hears it).
// Owner: BROWSE area.
import { useMemo, useSyncExternalStore } from "react";
import type { GameId, QueueItem } from "../../lib/api";
import { choiceKind, type ChoiceKind } from "./choiceWords";
import { getQueue, subscribeQueue } from "./useQueue";

export const PICK_EVENT = "gm-pick-variants";

/** Open the variant picker for a queue item that waits for a choice (Downloads' Pick button, a card's Pick badge). */
export function openVariantPicker(id: number) { window.dispatchEvent(new CustomEvent(PICK_EVENT, { detail: id })); }

/** Versions of the same thing inside a mod that is installed: their paths in it, the one for the game now first. */
export interface Versions { game: GameId; modId: string; name: string; all: string[]; now: string }
export const VERSIONS_EVENT = "gm-pick-version";
/** Open the same picker for them. */
export function openVersionPicker(v: Versions) { window.dispatchEvent(new CustomEvent(VERSIONS_EVENT, { detail: v })); }

/** What the row waits for, null when it waits for no choice. */
export function choiceNow(id: number): ChoiceKind | null {
  const i = getQueue().items.find((x) => x.id === id);
  return i?.state === "needsChoice" ? choiceKind(i) : null;
}
/** The row waits for the mod its files go into, not for parts to install. */
export const asksMod = (id: number): boolean => choiceNow(id) === "mod";

const RANK: Partial<Record<QueueItem["state"], number>> = { needsChoice: 4, installing: 3, downloading: 2, waiting: 1 };

/** The queue item for this mod that is still going (a pick first, then installing, downloading, waiting), if any. */
export function activeFor(list: QueueItem[], game: GameId, modId: number): QueueItem | undefined {
  let best: QueueItem | undefined;
  for (const i of list) {
    if (i.req.game !== game || i.req.gbModId !== modId) continue;
    const r = RANK[i.state];
    if (r && (!best || r > (RANK[best.state] ?? 0))) best = i;
  }
  return best;
}

export function useQueueItem(game: GameId, modId: number): QueueItem | undefined {
  // a progress event replaces only the item that moved, so only that mod's card redraws
  return useSyncExternalStore(subscribeQueue, () => activeFor(getQueue().items, game, modId));
}

/** A queue item's id and state, without its byte counts. */
export interface QueueStep { id: number; state: QueueItem["state"] }

/** What the queue is doing with this mod, if anything (0 asks about none). Only a change of state redraws, not
 *  every few bytes of a download. */
export function useQueueStep(game: GameId, modId: number): QueueStep | undefined {
  const key = useSyncExternalStore(subscribeQueue, () => {
    const q = modId ? activeFor(getQueue().items, game, modId) : undefined;
    return q ? `${q.state}:${q.id}` : "";
  });
  return useMemo(() => {
    if (!key) return undefined;
    const [state, id] = key.split(":");
    return { state: state as QueueItem["state"], id: Number(id) };
  }, [key]);
}

/** The GameBanana mods the queue is still getting for a game with each one's step, as "12:downloading:7,40:waiting:9":
 *  a string, so a download's progress redraws nothing. */
function goingKey(game: GameId): string {
  const best = new Map<number, QueueItem>();
  for (const i of getQueue().items) {
    const r = RANK[i.state];
    if (i.req.game !== game || !r) continue;
    const b = best.get(i.req.gbModId);
    if (!b || r > (RANK[b.state] ?? 0)) best.set(i.req.gbModId, i);
  }
  return [...best].sort((a, b) => a[0] - b[0]).map(([m, i]) => `${m}:${i.state}:${i.id}`).join(",");
}
const toMap = (key: string): ReadonlyMap<number, QueueStep> => new Map(!key ? [] : key.split(",").map((part) => {
  const [m, state, id] = part.split(":");
  return [Number(m), { state: state as QueueItem["state"], id: Number(id) }] as const;
}));

/** The GameBanana mods the queue is getting for a game right now (waiting, downloading, installing or waiting for a
 *  pick), with what it's doing. Right while something on screen uses the queue (useQueuedMods, useQueue). */
export const queuedNow = (game: GameId): ReadonlyMap<number, QueueStep> => toMap(goingKey(game));

export function useQueuedMods(game: GameId): ReadonlyMap<number, QueueStep> {
  const key = useSyncExternalStore(subscribeQueue, () => goingKey(game));
  return useMemo(() => toMap(key), [key]);
}
