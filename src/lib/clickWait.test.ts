// The one mechanism behind every click, key and drop: what a press starts shows on what was pressed, however the work
// gets there, and nothing else ever does. The ring itself (ui/ring.ts) is stood in for by a list of what it was told.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

interface FakeRing { on: unknown; at: number; far: Array<number | null>; pulses: number; free: boolean; ended: boolean | null }
const { rings } = vi.hoisted(() => ({ rings: [] as FakeRing[] }));
vi.mock("../ui/ring", () => ({
  drawRing: (on: unknown) => {
    const r: FakeRing = { on, at: performance.now(), far: [], pulses: 0, free: false, ended: null };
    rings.push(r);
    return { progress: (v: number | null) => { r.far.push(v); }, pulse: () => { r.pulses++; }, free: (v: boolean) => { r.free = v; }, end: (done: boolean) => { r.ended ??= done; } };
  },
  flashPress: () => {},
  pulseRing: () => {},
  ringSaysBusy: () => false,
}));

class FakeElement {
  isConnected = true;
  attrs = new Map<string, string>();
  constructor(public textContent = "Go", public tag = "button") {}
  closest(sel: string): FakeElement | null { return sel.split(",").some((s) => s.trim() === this.tag) ? this : null; }
  matches(sel: string) { return this.closest(sel) !== null; }
  getAttribute(k: string) { return this.attrs.get(k) ?? null; }
  hasAttribute(k: string) { return this.attrs.has(k); }
  getClientRects() { return this.isConnected ? [{}] : []; }
}
class FakeInput extends FakeElement { type = "text"; constructor() { super("", "input"); } }
type Handler = (e: unknown) => void;
const heard = new Map<string, Set<Handler>>();
const win = {
  setTimeout: (f: () => void, ms?: number) => globalThis.setTimeout(f, ms) as unknown as number,
  clearTimeout: (id: number) => globalThis.clearTimeout(id),
  requestAnimationFrame: (f: (t: number) => void) => globalThis.setTimeout(() => f(0), 16) as unknown as number,
  cancelAnimationFrame: (id: number) => globalThis.clearTimeout(id),
  addEventListener: (type: string, f: Handler) => { if (!heard.has(type)) heard.set(type, new Set()); heard.get(type)!.add(f); },
};
for (const [k, v] of Object.entries({ window: win, document: { getElementsByClassName: () => [], querySelectorAll: () => [] }, Element: FakeElement, HTMLElement: FakeElement, HTMLInputElement: FakeInput, HTMLTextAreaElement: class {}, HTMLImageElement: class {} })) vi.stubGlobal(k, v);

const { RING_MS, WORDS_MS, actsFor, background, clickWork, installClickWait, onUntold, opened, pillsNow, pressed, stillBusy, told, whenOver } = await import("./clickWait");
const { joins } = await import("./activity");
const { callEnded, callStarted, noteProgress } = await import("./progress");
installClickWait();

let stopped = false;
const send = (type: string, target: unknown, more: object = {}) => {
  stopped = false;
  const e = { type, target, detail: 1, clientX: 10, clientY: 10, preventDefault() {}, stopImmediatePropagation() { stopped = true; }, ...more };
  for (const f of [...(heard.get(type) ?? [])]) f(e);
};
/** Press `on` with the mouse; its handler runs unless the press was held back. */
const click = (on: unknown, handler: () => unknown) => { send("click", on); if (!stopped) handler(); return !stopped; };
const key = (k: string, target: unknown, handler: () => unknown) => {
  send("keydown", target, { key: k.split("+").pop(), ctrlKey: k.includes("Ctrl+"), altKey: false, shiftKey: false, metaKey: false });
  if (!stopped) handler();
  return !stopped;
};
/** A backend call or web request that answers after `ms`, noted the way activity.ts does it. */
const call = async (ms: number, work: Parameters<typeof clickWork>[0] = {}, fails = false) => {
  const end = clickWork(work);
  await new Promise<void>((done) => { globalThis.setTimeout(done, ms); });
  end(!fails, fails ? new Error("no") : undefined);
  if (fails) throw new Error("no");
};
const wait = (ms: number) => vi.advanceTimersByTimeAsync(ms);
const showing = () => rings.filter((r) => r.ended === null);

beforeEach(() => { vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance", "Date"] }); vi.advanceTimersByTime(5000); rings.length = 0; });
afterEach(async () => { await wait(60_000); vi.useRealTimers(); });

describe("what a click starts", () => {
  it("shows on the control after a tenth of a second, words or no words, and ends in a tick", async () => {
    const b = new FakeElement();
    click(b, () => call(500));
    await wait(RING_MS - 1);
    expect(rings).toEqual([]);
    await wait(2);
    expect(rings.map((r) => r.on)).toEqual([b]);
    await wait(500);
    expect(rings[0]!.ended).toBe(true);
    expect(pillsNow()).toEqual([]);
  });

  it("shows nothing for work done sooner", async () => {
    click(new FakeElement(), () => call(RING_MS - 20));
    await wait(1000);
    expect(rings).toEqual([]);
  });

  it("goes on through everything the job awaits: more calls, a short timer, a frame", async () => {
    const b = new FakeElement();
    let over = false;
    click(b, async () => {
      await call(300);
      await call(300);
      await new Promise<void>((done) => { win.setTimeout(done, 250); });
      await call(300);
      await new Promise<void>((done) => { win.requestAnimationFrame(() => done()); });
      await call(300);
      over = true;
    });
    for (let t = 0; t < 1400; t += 50) { await wait(50); if (t >= RING_MS && !over) expect(showing().map((r) => r.on)).toEqual([b]); }
    await wait(200);
    expect(over).toBe(true);
    expect(rings).toHaveLength(1);
    expect(rings[0]!.ended).toBe(true);
  });

  it("is not a timer that comes round every so often", async () => {
    let asked = 0;
    const poll = async () => { asked++; await call(200); win.setTimeout(() => { void poll(); }, 1000); };
    click(new FakeElement(), poll);
    await wait(5000);
    expect(asked).toBeGreaterThan(3);
    expect(rings).toHaveLength(1);
  });

  it("has no tick when it only said what it waited for", async () => {
    const b = new FakeElement();
    b.isConnected = false;
    click(b, () => call(500, { what: "Waiting on GameBanana" }));
    await wait(300);
    expect(pillsNow().map((p) => [p.what, p.state])).toEqual([["Waiting on GameBanana", "works"]]);
    await wait(300);
    expect(pillsNow()).toEqual([]);
  });

  it("goes to the messages when the control goes away", async () => {
    const b = new FakeElement();
    click(b, () => call(2000, { what: "Reading the Mods folder" }));
    await wait(300);
    expect(pillsNow()).toEqual([]);
    b.isConnected = false;
    await wait(150);
    expect(rings[0]!.ended).toBe(false);
    expect(pillsNow().map((p) => [p.what, p.state])).toEqual([["Reading the Mods folder", "works"]]);
    await wait(1700);
    expect(pillsNow().map((p) => p.state)).toEqual(["done"]);
    await wait(1500);
    expect(pillsNow()).toEqual([]);
  });

  it("says what it's doing after a second, how far it is, and lets the message take over", async () => {
    callStarted("migrate_import");
    click(new FakeElement(), async () => { await call(3000, { what: "Bringing in mods", cmd: "migrate_import" }); told(); });
    await wait(WORDS_MS - 100);
    expect(pillsNow()).toEqual([]);
    noteProgress("migrate_import", 0.5, 12, 24);
    await wait(300);
    expect(pillsNow().map((p) => [p.what, p.progress, p.steps])).toEqual([["Bringing in mods", 0.5, { done: 12, total: 24 }]]);
    expect(rings[0]!.far.at(-1)).toBe(0.5);
    await wait(2000);
    callEnded("migrate_import");
    expect(pillsNow()).toEqual([]);
  });

  it("never puts a message up while a game starts or closes: the Play button says it, wherever the start came from", async () => {
    for (const cmd of ["game_launch", "game_cancel", "game_close", "game_stop"]) {
      click(new FakeElement(), async () => { await call(20000, { what: "Starting the game", cmd }); });
      pressed("Ctrl+Enter", async () => { await call(20000, { what: "Starting the game", cmd }); });
      for (const ms of [300, 1000, 15000]) { await wait(ms); expect(pillsNow(), `${cmd} after ${ms}`).toEqual([]); }
      await wait(6000);
      expect(pillsNow()).toEqual([]);
    }
  });

  it("never starts twice, and a second press is answered", async () => {
    const b = new FakeElement();
    let runs = 0;
    const job = () => { runs++; return call(1000); };
    expect(click(b, job)).toBe(true);
    await wait(30);
    expect(click(b, job)).toBe(false);
    expect(rings.map((r) => r.pulses)).toEqual([1]);
    await wait(300);
    click(b, job);
    expect([runs, rings[0]!.pulses]).toEqual([1, 2]);
    await wait(1200);
    expect(click(b, job)).toBe(true);
    expect(runs).toBe(2);
  });

  it("never takes a press's own work for a press before it, whichever way it clicks", async () => {
    // the first key after a start: a key handler reads a setting on the way, then the browser clicks
    const enterKey = { key: "Enter", ctrlKey: false, altKey: false, shiftKey: false, metaKey: false };
    const b = new FakeElement();
    let runs = 0;
    const job = () => { runs++; return call(1000); };
    send("keydown", b, enterKey); void call(500);
    expect(click(b, job)).toBe(true);
    await wait(300);
    // held down, the key comes again and again; let go and pressed once more, it is a second press
    send("keydown", b, { ...enterKey, repeat: true });
    expect([stopped, rings.map((r) => r.pulses)]).toEqual([true, [0]]);
    send("keydown", b, enterKey);
    expect([stopped, runs, rings.map((r) => r.pulses)]).toEqual([true, 1, [1]]);
    // Space clicks when it's let go, a moment later
    const c = new FakeElement(), space = { ...enterKey, key: " " };
    send("keydown", c, space); void call(500);
    await wait(80);
    send("keyup", c, space);
    expect(click(c, job)).toBe(true);
    // the mouse: something reads a setting on the way down
    const d = new FakeElement();
    send("pointerdown", d); void call(500);
    await wait(80);
    send("pointerup", d);
    expect(click(d, job)).toBe(true);
    await wait(200);
    send("pointerdown", d); send("pointerup", d);
    expect(click(d, job)).toBe(false);
    // the controller clicks from its own press
    const f = new FakeElement();
    const padA = () => { let went = false; pressed("pad a", () => { void call(500); went = click(f, job); }); return went; };
    expect(padA()).toBe(true);
    await wait(700);
    expect([padA(), runs]).toEqual([false, 4]);
    // a label's click comes twice, the second for its box
    const l = new FakeElement("", "label.toggle");
    send("click", l); void call(500);
    expect(click(l, job)).toBe(true);
  });

  it("answers a press that can't start because something else still runs", async () => {
    const b = new FakeElement();
    click(b, () => call(2000));
    await wait(40);
    // one thing at a time: asked for from another button, the first one shows it's still on it
    click(new FakeElement(), () => { stillBusy(); });
    await wait(300);
    expect(rings.map((r) => [r.on, r.pulses])).toEqual([[b, 1]]);
  });

  it("waits with work that runs already, started by something else", async () => {
    let through!: () => void;
    const scan = new Promise<void>((done) => { through = done; });
    const b = new FakeElement();
    click(b, () => joins(scan, { what: "Reading the Mods folder" }));
    await wait(300);
    expect(showing().map((r) => r.on)).toEqual([b]);
    through();
    await wait(110);
    expect(rings[0]!.ended).toBe(true);
  });

  it("lets a control that became another one be pressed (Ask that turned into Stop)", async () => {
    const b = new FakeElement("Ask");
    click(b, () => { b.textContent = "Stop"; return call(1000); });
    await wait(200);
    expect(rings[0]!.free).toBe(true);
    expect(click(b, () => {})).toBe(true);
  });

  it("ends at once when it fails, and a failure nobody told of is said", async () => {
    const said: unknown[] = [];
    onUntold((e) => said.push(e));
    click(new FakeElement(), () => call(500, {}, true).catch(() => {}));
    await wait(502);
    expect(rings[0]!.ended).toBe(false);
    expect(said).toHaveLength(1);
    click(new FakeElement(), () => call(500, {}, true).catch(() => { told(); }));
    await wait(600);
    expect(said).toHaveLength(1);
  });
});

describe("what isn't a click's", () => {
  it("marks nothing for a page that loads by itself, or work that starts on its own", async () => {
    void call(3000);
    globalThis.setTimeout(() => { void call(3000); }, 200);
    await wait(4000);
    expect(rings).toEqual([]);
    expect(pillsNow()).toEqual([]);
  });

  it("marks nothing for what a page or window reads as it opens, only for what the click did", async () => {
    click(new FakeElement(), () => { opened(); void call(2000); });
    await wait(1500);
    expect(rings).toEqual([]);
    const b = new FakeElement();
    click(b, () => { void call(2000); opened(); void call(4000); });
    await wait(2300);
    expect(rings.map((r) => [r.on, r.ended])).toEqual([[b, true]]);
  });

  it("ends in a tick only where nothing else shows that it worked", async () => {
    const rescan = new FakeElement("Rescan"), follow = new FakeElement("Following"), remove = new FakeElement("Trash"), knob = new FakeElement("", "label.toggle");
    click(rescan, () => call(500, { cmd: "library_scan" }));
    click(follow, async () => { await call(500); follow.textContent = "Follow"; });
    click(remove, () => call(500, { cmd: "mods_remove" }));
    click(knob, () => call(500, { cmd: "settings_set" }));
    await wait(1500);
    expect(rings.map((r) => [r.on, r.ended])).toEqual([[rescan, true], [follow, false], [remove, false], [knob, false]]);
  });

  it("never puts a ring on a mod's thumbnail, and a second click there counts", async () => {
    class FakeCard extends FakeElement { matches(sel: string) { return sel.includes(".gb-card") || super.matches(sel); } }
    const card = new FakeCard("Belle");
    click(card, () => call(3000));
    await wait(1500);
    expect(rings).toEqual([]);
    expect(pillsNow()).toEqual([]);
    expect(click(card, () => call(500))).toBe(true);
    // the name, beside the button with the picture
    click(new FakeElement("Belle", ".mod-card"), () => call(500));
    await wait(3000);
    expect(rings.filter((r) => r.on === null || r.on === card)).toEqual([]);
  });

  it("says what a card's menu started, which nothing else would show", async () => {
    class FakeCard extends FakeElement { matches(sel: string) { return sel.includes(".gb-card") || super.matches(sel); } }
    const card = new FakeCard("Belle");
    click(new FakeElement("Install latest"), () => { actsFor(card as unknown as Element, true); return call(3000, { what: "Asking GameBanana" }); });
    await wait(RING_MS + 1);
    expect(rings).toEqual([]);
    expect(pillsNow().map((x) => [x.what, x.state])).toEqual([["Asking GameBanana", "works"]]);
    await wait(3000);
    expect(pillsNow().map((x) => x.state)).toEqual(["done"]);
  });

  it("marks nothing for a part of the page that appears a moment after the page did", async () => {
    click(new FakeElement(), () => { opened(); void Promise.resolve().then(() => Promise.resolve()).then(() => call(2000)); });
    await wait(1500);
    expect(rings).toEqual([]);
    expect(pillsNow()).toEqual([]);
  });

  it("marks nothing for a list read again in the background, or for a later click's own turn", async () => {
    click(new FakeElement(), () => { background(() => call(2000)); });
    await wait(50);
    void call(2000);
    await wait(1500);
    expect(rings).toEqual([]);
  });

  it("marks nothing for letters typed in a field", async () => {
    key("a", new FakeInput(), () => call(1000));
    await wait(1500);
    expect([rings, pillsNow()]).toEqual([[], []]);
  });
});

describe("a press with no control", () => {
  it("shows a shortcut's work in the messages, and pressing it again only says it's still on it", async () => {
    const page = new FakeElement("", "main");
    let runs = 0;
    const undo = () => { runs++; return call(2000, { what: "Restoring files" }); };
    key("Ctrl+z", page, undo);
    await wait(RING_MS + 10);
    expect(rings).toEqual([]);
    expect(pillsNow().map((p) => [p.what, p.pulses])).toEqual([["Restoring files", 0]]);
    expect(key("Ctrl+z", page, undo)).toBe(false);
    expect([runs, pillsNow()[0]!.pulses]).toEqual([1, 1]);
  });

  it("does the same for the controller and for files dropped on the window", async () => {
    pressed("pad x", () => { void call(1000, { what: "Reloading" }); });
    pressed("", () => { void call(1000, { what: "Installing" }); });
    await wait(RING_MS + 10);
    expect(pillsNow().map((p) => p.what)).toEqual(["Reloading", "Installing"]);
    let again = false;
    pressed("pad x", () => { again = true; });
    expect(again).toBe(false);
  });
});

describe("whenOver", () => {
  it("holds a switch where it was flipped until its work is through", async () => {
    let held = true;
    click(new FakeElement("", "label.toggle"), () => { void call(700); whenOver(() => { held = false; }); });
    await wait(650);
    expect(held).toBe(true);
    await wait(100);
    expect(held).toBe(false);
    held = true;
    click(new FakeElement("", "label.toggle"), () => { whenOver(() => { held = false; }); });
    await wait(1);
    expect(held).toBe(false);
  });

  it("says whether it worked, so a refused switch goes back at once", async () => {
    const said: boolean[] = [];
    for (const fails of [false, true]) {
      click(new FakeElement("", "label.toggle"), () => { void call(300, {}, fails).catch(() => told()); whenOver((ok) => { said.push(ok); }); });
      await wait(400);
    }
    click(new FakeElement("", "label.toggle"), () => { whenOver((ok) => { said.push(ok); }); });
    await wait(1);
    expect(said).toEqual([true, false, false]);
  });
});
