import { describe, expect, it } from "vitest";
import type { QueueItem } from "../../lib/api";
import { step, type Batch } from "./share";

type State = Partial<QueueItem> & { state: QueueItem["state"] } & Record<string, unknown>;
const row = (id: number, size: number, s: State, req: object = {}) =>
  ({ id, req: { game: "zzz", size, meta: {}, ...req }, addedAt: 1, finishedAt: null, ...s }) as unknown as QueueItem;
const loading = (id: number, size: number, part: number) => row(id, size, { state: "downloading", received: size * part, total: size });
/** Plays these queues one after another. */
const play = (...queues: QueueItem[][]) => queues.reduce<Batch | null>((b, q) => step(b, q), null);

describe("how far the downloads are together", () => {
  it("is nothing while the queue rests, finished rows or not", () => {
    expect(play([])).toBeNull();
    expect(play([row(1, 10, { state: "done" }), row(2, 10, { state: "failed" }), row(3, 10, { state: "needsChoice" })])).toBeNull();
  });
  it("counts running, waiting and done rows by their size", () => {
    const b = play([loading(1, 900, 0), row(2, 100, { state: "waiting" })], [row(1, 900, { state: "done" }), loading(2, 100, 0)])!;
    expect(b.value).toBeCloseTo(.9);
    expect(b.over).toBe(false);
  });
  it("leaves out paused rows, and takes them back where they were", () => {
    const paused = { state: "waiting", paused: { received: 50, total: 100 } } as const;
    expect(play([loading(1, 100, .5)], [row(1, 100, paused)])).toBeNull();
    const b = play([loading(1, 100, .5), loading(2, 100, 0)], [row(1, 100, paused), loading(2, 100, .5)])!;
    expect(b.raw).toBeCloseTo(.45);
    expect(step(b, [row(1, 100, { state: "waiting" }), loading(2, 100, .5)])!.raw).toBeCloseTo(.45);
  });
  it("leaves out what was done before the batch began", () => {
    expect(play([row(1, 900, { state: "done" })], [row(1, 900, { state: "done" }), loading(2, 100, .5)])!.value).toBeCloseTo(.45);
  });
  it("never falls when more is queued, and still comes to the end", () => {
    const half = play([loading(1, 100, .5)])!;
    const more = step(half, [loading(1, 100, .5), row(2, 5000, { state: "waiting" })])!;
    expect(more.raw).toBeLessThan(half.raw);
    expect(more.value).toBe(half.value);
    let b = more, last = b.value;
    for (let p = 0; p <= 1; p += .05) { b = step(b, [row(1, 100, { state: "done" }), loading(2, 5000, p)])!; expect(b.value).toBeGreaterThanOrEqual(last); expect(b.value).toBeLessThan(1); last = b.value; }
    b = step(b, [row(1, 100, { state: "done" }), row(2, 5000, { state: "done" })])!;
    expect(b.value).toBe(1);
    expect(b.over).toBe(true);
  });
  it("doesn't run ahead when unpacking and putting in place each count from nothing", () => {
    const at = (done: number) => [row(1, 100, { state: "installing", progress: { step: "", done, total: 10, mods: [], placed: 0 } })];
    const once = play([loading(1, 100, 0)], at(9))!.value;
    expect(play([loading(1, 100, 0)], at(9), at(0), at(9), at(0), at(9))!.value).toBeCloseTo(once);
  });
  it("keeps finished rows that were cleared from the list", () => {
    const b = play([loading(1, 100, .5), loading(2, 100, 0)], [row(1, 100, { state: "done" }), loading(2, 100, 0)], [loading(2, 100, .5)])!;
    expect(b.value).toBeCloseTo((100 + 45) / 200);
  });
  it("marks a failed row and stops where it was when nothing else came", () => {
    const b = play([loading(1, 100, .4)], [row(1, 100, { state: "failed", message: "" })])!;
    expect(b).toMatchObject({ failed: true, over: true });
    expect(b.value).toBeCloseTo(.36);
    const rest = play([loading(1, 100, .4), loading(2, 100, 0)], [row(1, 100, { state: "failed", message: "" }), row(2, 100, { state: "done" })])!;
    expect(rest).toMatchObject({ failed: true, over: true, value: 1 });
    expect(step(rest, [row(1, 100, { state: "waiting" }), row(2, 100, { state: "done" })])).toMatchObject({ failed: false, over: false, value: 0 });
  });
  it("goes at once when everything was cancelled", () => {
    expect(play([loading(1, 100, .4)], [row(1, 100, { state: "cancelled" })])).toBeNull();
    expect(play([loading(1, 100, .4)], [])).toBeNull();
  });
  it("takes a choice to make as done, and as running again once made", () => {
    const pick = play([loading(1, 100, .4), loading(2, 100, 0)], [row(1, 100, { state: "needsChoice" }), loading(2, 100, 0)])!;
    expect(pick.value).toBeCloseTo(.5);
    const b = step(pick, [row(1, 100, { state: "waiting", archive: "a.zip" }), row(2, 100, { state: "done" })])!;
    expect(b.over).toBe(false);
    expect(b.value).toBeLessThan(1);
  });
  it("counts rows of unknown size like the others, and local files by their install", () => {
    expect(play([loading(1, 300, 0), row(2, 0, { state: "waiting", archive: "a.zip" })])!.value).toBeCloseTo(.45);
    const local = row(1, 0, { state: "installing", progress: { step: "", done: 5, total: 10, mods: [], placed: 0 } }, { localPath: "C:/a.zip" });
    expect(play([local])!.value).toBeCloseTo(.495);
  });
  it("is the same object while nothing new starts after the end", () => {
    const end = play([loading(1, 100, .4)], [row(1, 100, { state: "done" })])!;
    expect(step(end, [row(1, 100, { state: "done" })])).toBe(end);
  });
});
