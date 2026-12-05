import { describe, expect, it } from "vitest";
import { oneAtATime, oneAtATimeBy } from "./rerun";

function gate() {
  let open!: () => void;
  const p = new Promise<void>((r) => { open = r; });
  return { p, open };
}

describe("oneAtATime", () => {
  it("runs once more after a burst of calls, never two at once", async () => {
    const gates: ReturnType<typeof gate>[] = [];
    let running = 0, most = 0, runs = 0;
    const call = oneAtATime(async () => {
      runs++; running++; most = Math.max(most, running);
      const g = gate(); gates.push(g);
      await g.p;
      running--;
    });
    const first = call();
    const second = call();
    const third = call();
    expect(second).toBe(third);
    expect(runs).toBe(1);
    gates[0]!.open();
    await first;
    await Promise.resolve();
    expect(runs).toBe(2);
    gates[1]!.open();
    await second;
    expect(runs).toBe(2);
    expect(most).toBe(1);
  });

  it("runs again after a failed run", async () => {
    let runs = 0;
    const call = oneAtATime(async () => { runs++; if (runs === 1) throw new Error("x"); });
    const a = call();
    const b = call();
    await expect(a).rejects.toThrow("x");
    await b;
    expect(runs).toBe(2);
    await call();
    expect(runs).toBe(3);
  });

  it("keeps keys apart", async () => {
    const seen: string[] = [];
    const call = oneAtATimeBy(async (k: string) => { seen.push(k); });
    await Promise.all([call("a"), call("b")]);
    expect(seen.sort()).toEqual(["a", "b"]);
  });
});
