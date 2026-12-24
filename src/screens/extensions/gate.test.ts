// The checks between an extension's page and the library, one by one and in a flood.
import { describe, expect, it } from "vitest";
import type { ExtAbility, InstalledExt } from "../../lib/api";
import { CHANGES, Line, MAX_MODS, Pace, idNumber, idsOf, mayChange, mayUse } from "./gate";

const ext = (manage: ExtAbility[], more: Partial<InstalledExt> = {}) =>
  ({ id: "wears", enabled: true, taken: [], manifest: { name: "Build notes", permissions: { library: true, player: false, net: [], files: [], manage } }, ...more }) as unknown as InstalledExt;
const clicked = { pressed: true, onScreen: true };

describe("what a change needs", () => {
  it("is the ability of its own, whatever else the package has", () => {
    for (const [method, needs] of Object.entries(CHANGES)) {
      const others = (["mods", "options", "profiles", "install", "menu"] as ExtAbility[]).filter((a) => a !== needs);
      expect(() => mayChange(ext(others), method, clicked, new Pace(), 0)).toThrow("Build notes doesn't ask for");
      expect(() => mayChange(ext([needs]), method, clicked, new Pace(), 0)).not.toThrow();
    }
  });
  it("is a click in a page on screen", () => {
    expect(() => mayChange(ext(["mods"]), "setMods", { pressed: false, onScreen: true }, new Pace(), 0)).toThrow("only right after someone clicks");
    expect(() => mayChange(ext(["mods"]), "setMods", { pressed: true, onScreen: false }, new Pace(), 0)).toThrow("Only a page on screen");
  });
  it("stops once the permission is taken away or the package is off", () => {
    expect(() => mayUse(ext(["mods"], { taken: ["manage:mods"] }), "mods")).toThrow("You took away the permission Build notes needs");
    expect(() => mayUse(ext(["mods", "options"], { taken: ["manage:mods"] }), "options")).not.toThrow();
    expect(() => mayUse(ext(["mods"], { enabled: false }), "mods")).toThrow("turned off");
  });
});

describe("how much at once", () => {
  it("lets four changes a second through, of ten thousand", () => {
    const pace = new Pace();
    let went = 0;
    for (let i = 0; i < 10_000; i++) { try { mayChange(ext(["mods"]), "setMods", clicked, pace, i * 0.09); went++; } catch { /* refused */ } }
    expect(went).toBe(4);
    expect(() => pace.take(2000)).not.toThrow();
  });
  it("takes one id or a list of up to 50, each once", () => {
    expect(idsOf("a")).toEqual(["a"]);
    expect(idsOf(["a", "b", "a"])).toEqual(["a", "b"]);
    expect(() => idsOf(Array.from({ length: MAX_MODS + 1 }, (_, i) => `m${i}`))).toThrow("50 mods at a time");
    expect(idsOf(Array.from({ length: 200 }, () => "same"))).toHaveLength(1);
    for (const no of [[], [""], [1], [null], undefined, {}, [["a"]]]) expect(() => idsOf(no)).toThrow();
  });
  it("answers a flood of calls late or not at all, never all at once", async () => {
    const line = new Line();
    let now = 0, most = 0, ran = 0;
    const job = async () => { now++; most = Math.max(most, now); await new Promise((r) => setTimeout(r, 1)); now--; ran++; };
    const said = await Promise.allSettled(Array.from({ length: 10_000 }, () => line.run(job, 0)));
    expect(most).toBeLessThanOrEqual(6);
    expect(ran).toBe(206);
    expect(said.filter((r) => r.status === "rejected")).toHaveLength(10_000 - 206);
  });
  it("limits quick calls that never wait, too", async () => {
    const line = new Line();
    let ran = 0;
    for (let i = 0; i < 10_000; i++) await line.run(async () => { ran++; }, 0).catch(() => {});
    expect(ran).toBe(300);
    await line.run(async () => { ran++; }, 1000);
    expect(ran).toBe(301);
  });
  it("lets the next call through after one that failed", async () => {
    const line = new Line(1);
    await expect(line.run(async () => { throw new Error("x"); })).rejects.toThrow("x");
    await expect(line.run(async () => "y")).resolves.toBe("y");
  });
});

it("reads page and file numbers, never an address", () => {
  expect(idNumber(12, "page")).toBe(12);
  expect(idNumber("534637", "page")).toBe(534637);
  for (const no of ["https://gamebanana.com/mods/1", "https://evil.example/x.zip", "1e3", 1.5, -1, 0, NaN, null, undefined, {}, "12; x"]) expect(() => idNumber(no, "page")).toThrow("page must be a number");
});
