// The toast that offers Undo and Redo: its button gets the work to wait for (so it can show it's busy), and the toast
// goes once its Redo can't do anything any more.
import { beforeEach, describe, expect, it, vi } from "vitest";

interface Shown { text: string; label?: string; run?: () => void | Promise<void> }
const { shown, ids } = vi.hoisted(() => ({ shown: new Map<number, Shown>(), ids: { next: 1 } }));
vi.mock("../ui/toast", () => {
  const as = (text: string, action?: { label: string; run: () => void | Promise<void> }): Shown => ({ text, label: action?.label, run: action?.run });
  return {
    toast: (text: string, _tone: unknown, action?: Parameters<typeof as>[1]) => { shown.set(ids.next, as(text, action)); return ids.next++; },
    retoast: (id: number, text: string, action?: Parameters<typeof as>[1]) => shown.has(id) && !!shown.set(id, as(text, action)),
    dismissToast: (id: number) => { shown.delete(id); },
  };
});

const { canUndo, Gone, record, toastUndo, undo } = await import("./history");
const only = () => [...shown.values()][0]!;

beforeEach(() => shown.clear());

describe("the Undo and Redo toast", () => {
  it("gives its button work that lasts as long as the redo", async () => {
    let finish = () => {};
    record({ label: "Brought in mods", undo: async () => {}, redo: () => new Promise<void>((done) => { finish = done; }) });
    await only().run!();
    expect(only().label).toBe("Redo");
    let over = false;
    const work = Promise.resolve(only().run!()).then(() => { over = true; });
    await new Promise((r) => setTimeout(r, 5));
    expect(over).toBe(false);
    expect(only().label).toBe("Redo");
    finish();
    await work;
    expect(only().label).toBe("Undo");
  });

  it("with words of its own turns into Redo too, undone from its button or from anywhere else", async () => {
    let finish = () => {};
    const step = () => record({ label: "Brought in mods", undo: () => new Promise<void>((done) => { finish = done; }), redo: async () => {} }, true);
    const e = step();
    toastUndo(e, "Brought in 115 mods and made 2 profiles.");
    let over = false;
    const work = Promise.resolve(only().run!()).then(() => { over = true; });
    await new Promise((r) => setTimeout(r, 5));
    // the button waits for the work, so the toast can stay up meanwhile
    expect(over).toBe(false);
    finish();
    await work;
    expect([...shown.values()].map((x) => [x.text, x.label])).toEqual([["Undone: brought in mods.", "Redo"]]);

    shown.clear();
    toastUndo(step(), "Brought in 3 mods.");
    const all = undo();
    await new Promise((r) => setTimeout(r, 5));
    finish();
    await all;
    expect([...shown.values()].map((x) => x.label)).toEqual(["Redo"]);
  });

  it("goes when the undo can never work, says why, and leaves the step before it to undo", async () => {
    while (canUndo()) await undo();
    shown.clear();
    const undone: string[] = [];
    record({ label: "Turned off a mod", undo: async () => { undone.push("off"); }, redo: async () => {} }, true);
    const e = record({ label: "Removed the mod", undo: async () => { throw new Gone("Couldn't bring back Maid"); }, redo: async () => {} });
    await only().run!();
    expect(e.state).toBe("gone");
    expect([...shown.values()].map((x) => [x.text, x.label])).toEqual([["Couldn't bring back Maid", undefined]]);
    expect(await undo()).toBe(true);
    expect(undone).toEqual(["off"]);
  });

  it("goes when a new change means its redo can't run any more", async () => {
    record({ label: "Turned off a mod", undo: async () => {}, redo: async () => {} });
    await only().run!();
    expect([...shown.values()].map((x) => x.label)).toEqual(["Redo"]);
    record({ label: "Hid a mod", undo: async () => {}, redo: async () => {} });
    expect([...shown.values()].map((x) => x.text)).toEqual(["Hid a mod."]);
  });
});
