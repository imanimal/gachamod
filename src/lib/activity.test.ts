import { describe, expect, it } from "vitest";
import { HOLD, LONG, standsStill, type Task } from "./activity";

const NOW = 1_000_000;
let n = 0;
const task = (what: string, ago: number, over: Partial<Task> = {}): Task => ({ id: ++n, what, hold: LONG, started: NOW - ago, cmd: "x", ...over });

describe("what gachamod waits on", () => {
  it("calls gachamod stuck only when several of its own jobs stand still for a minute", () => {
    const own = [task("a", 161_000), task("b", 161_000), task("c", 160_000)];
    expect(standsStill(own, NOW)).toBe(true);
    expect(standsStill(own.slice(1), NOW)).toBe(false);
    expect(standsStill(own.map((x) => ({ ...x, started: NOW - 30_000 })), NOW)).toBe(false);
    // a slow GameBanana, a launcher that asks something, a download in the window: none of them is a fault in gachamod
    expect(standsStill([...own.slice(1), task("d", 200_000, { hold: HOLD.gb }), task("e", 200_000, { hold: HOLD.game }), task("f", 200_000, { cmd: undefined })], NOW)).toBe(false);
  });
});
