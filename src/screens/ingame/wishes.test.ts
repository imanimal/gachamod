import { describe, expect, it } from "vitest";
import { overtakes, SETTLE_MS, wanted, Wishes, type Wish } from "./wishes";

/** Time that only moves when told, and a backend whose calls take as long as the test says. */
function stage() {
  let now = 0;
  let timers: Array<{ at: number; f: () => void }> = [];
  const turn = async () => { for (let i = 0; i < 12; i++) await Promise.resolve(); };
  const w = new Wishes({
    now: () => now,
    set: (f, ms) => { const t = { at: now + ms, f }; timers.push(t); return t as unknown as ReturnType<typeof setTimeout>; },
    clear: (t) => { timers = timers.filter((x) => x !== (t as unknown)); },
  });
  const sent: string[] = [], ended: string[] = [];
  const pass = async (ms: number) => {
    for (let i = 0; i < ms; i++) {
      now++;
      const due = timers.filter((t) => t.at <= now);
      timers = timers.filter((t) => t.at > now);
      for (const t of due) t.f();
      await turn();
    }
  };
  /** `takes`: how long the call takes; `fails`: it is refused then. */
  const wish = (over: Partial<Wish> & { name: string }, takes = 400, fails = false): Wish => ({
    lane: "Ellen", at: over.name, ...over,
    send: ({ counts }) => new Promise((done, no) => {
      sent.push(over.name);
      timers.push({ at: now + takes, f: () => { ended.push(`${over.name}${counts() ? "" : " old"}${fails ? " refused" : ""}`); if (fails) no(new Error("gone")); else done(); } });
    }),
  });
  const pick = (slot: number, takes?: number, fails?: boolean, lane = "Ellen") => wish({ name: `${lane} ${slot}`, lane, slot, swift: true }, takes, fails);
  const mod = (id: string, on: boolean, alone = false, takes?: number) => wish({ name: `${id} ${on ? "on" : "off"}`, mod: id, on, alone }, takes);
  /** What the menu shows for Ellen, who has `slot` in the backend. */
  const shows = (slot: number) => wanted({ slot, on: new Set() }, w.of("Ellen"), (s) => (s ? `s${s}` : undefined), () => true).slot;
  return { w, sent, ended, pass, pick, mod, shows };
}

describe("clicks on a character's skins", () => {
  it("shows the last of ten quick ones from the first moment, and sends the first and the last", async () => {
    const { w, sent, ended, pass, pick, shows } = stage();
    for (let i = 1; i <= 10; i++) {
      w.ask(pick(i));
      expect(shows(0)).toBe(i);
      await pass(100);
      expect(shows(0)).toBe(i);
      expect(w.newest()?.at).toBe(`Ellen ${i}`);
    }
    await pass(2000);
    expect(sent).toEqual(["Ellen 1", "Ellen 10"]);
    expect(ended).toEqual(["Ellen 1 old", "Ellen 10"]);
    expect(w.any).toBe(false);
  });

  it("doesn't wait for an older one's answer, and its late answer changes nothing", async () => {
    const { w, sent, ended, pass, pick, shows } = stage();
    w.ask(pick(1, 5000));
    await pass(300);
    w.ask(pick(2, 200));
    await pass(SETTLE_MS + 5);
    expect(sent).toEqual(["Ellen 1", "Ellen 2"]);
    await pass(300);
    expect(ended).toEqual(["Ellen 2"]);
    // the first is still under way, and never comes back on screen
    expect([w.any, w.of("Ellen").length, shows(2)]).toEqual([false, 0, 2]);
    await pass(5000);
    expect(ended).toEqual(["Ellen 2", "Ellen 1 old"]);
    expect(shows(2)).toBe(2);
  });

  it("goes back to what is true when the last one is refused, once", async () => {
    const { w, pass, pick, shows } = stage();
    const idle: string[] = [];
    w.onIdle = (lane, last, ok) => idle.push(`${lane} ${last.at} ${ok}`);
    w.ask(pick(1));
    await pass(50);
    w.ask(pick(2, 100, true));
    expect(shows(0)).toBe(2);
    await pass(1000);
    expect(shows(1)).toBe(1);
    expect(idle).toEqual(["Ellen Ellen 2 false"]);
  });

  it("sends each character's at once", async () => {
    const { w, sent, pass, pick } = stage();
    w.ask(pick(1, 3000));
    await pass(10);
    w.ask(pick(4, 3000, false, "Jane"));
    expect(sent).toEqual(["Ellen 1", "Jane 4"]);
    expect(w.of().length).toBe(2);
    expect(w.newest()?.lane).toBe("Jane");
  });

  it("sends the last one when the menu closes in the middle", async () => {
    const { w, sent, pass, pick } = stage();
    w.ask(pick(1));
    await pass(60);
    w.ask(pick(2));
    w.hurry();
    expect(sent).toEqual(["Ellen 1", "Ellen 2"]);
    await pass(1000);
    expect(sent.length).toBe(2);
  });
});

describe("clicks on mods beside the skins", () => {
  it("go one after the other, and only one that is overtaken stays out", async () => {
    const { w, sent, pass, mod } = stage();
    // a face and a hair don't change the same parts, two coats do
    w.clash = (a, b) => a.startsWith("coat") && b.startsWith("coat");
    w.ask(mod("face", true, true));
    await pass(50);
    w.ask(mod("coat1", true, true));
    w.ask(mod("coat2", true, true));
    w.ask(mod("hair", true));
    expect(sent).toEqual(["face on"]);
    await pass(2000);
    expect(sent).toEqual(["face on", "coat2 on", "hair on"]);
  });

  it("wait for a pick and hold the next one", async () => {
    const { w, sent, pass, pick, mod } = stage();
    w.ask(pick(1, 500));
    await pass(200);
    w.ask(mod("hair", false, false, 500));
    await pass(200);
    expect(sent).toEqual(["Ellen 1"]);
    w.ask(pick(2, 500));
    expect(w.of("Ellen").map((x) => x.at)).toEqual(["hair off", "Ellen 2"]);
    await pass(2000);
    expect(sent).toEqual(["Ellen 1", "hair off", "Ellen 2"]);
  });

  it("ends on the last of on and off", async () => {
    const { w, sent, pass, mod } = stage();
    for (let i = 0; i < 7; i++) { w.ask(mod("hair", i % 2 === 0)); await pass(60); }
    await pass(2000);
    expect(sent).toEqual(["hair on"].concat("hair on"));
  });
});

describe("what the menu shows meanwhile", () => {
  const at = (s: number) => (s ? `s${s}` : undefined);
  const w = (over: Partial<Wish>): Wish => ({ lane: "Ellen", at: "", send: async () => {}, ...over });
  const show = (base: { slot: number; on: string[] }, list: Wish[], clash = (a: string, b: string) => a !== "hair" && b !== "hair") => {
    const r = wanted({ slot: base.slot, on: new Set(base.on) }, list, at, clash);
    return [r.slot, [...r.on].sort().join(), [...r.way].sort().join()];
  };
  it("takes the mark off what the click takes the place of, and nothing else", () => {
    expect(show({ slot: 1, on: ["hair", "coat"] }, [w({ slot: 2 })])).toEqual([2, "hair", "s2"]);
    expect(show({ slot: 1, on: ["hair"] }, [w({ mod: "coat", on: true, alone: true })])).toEqual([0, "coat,hair", "coat"]);
    expect(show({ slot: 1, on: [] }, [w({ mod: "hair", on: true, alone: true })])).toEqual([1, "hair", "hair"]);
    expect(show({ slot: 1, on: ["coat"] }, [w({ mod: "cape", on: true })])).toEqual([1, "cape,coat", "cape"]);
    expect(show({ slot: 1, on: ["hair"] }, [w({ slot: 0 }), w({ mod: "hair", on: false })])).toEqual([0, "", ""]);
  });
  it("overtakes only its own kind", () => {
    const all = () => true;
    expect(overtakes(w({ slot: 2 }), w({ slot: 1 }), all)).toBe(true);
    expect(overtakes(w({ slot: 2 }), w({ slot: 1, lane: "Jane" }), all)).toBe(false);
    expect(overtakes(w({ slot: 2 }), w({ mod: "hair", on: true }), all)).toBe(false);
    expect(overtakes(w({ mod: "a", on: true, alone: true }), w({ mod: "b", on: false }), all)).toBe(false);
    expect(overtakes(w({ mod: "a", on: true }), w({ mod: "b", on: true }), all)).toBe(false);
  });
});
