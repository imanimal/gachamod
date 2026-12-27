// "Works" and "Doesn't work": the buttons show it at once, a failed save puts them back, and taking a "Doesn't work" back ends that too.
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { FixMade } from "../../lib/api";
import type { Made } from "./made";

const fake = vi.hoisted(() => ({ log: [] as string[], list: [] as FixMade[], fails: false }));
vi.mock("../../lib/api", () => ({
  errorText: (e: Error) => e.message,
  fixes: { vote: async (_: string, id: number, works: boolean | null) => { fake.log.push(`saved with ${fake.list[0]!.vote}`); if (fake.fails) throw new Error("the disk is full"); fake.log.push(`${id} ${works}`); } },
}));
vi.mock("../../lib/failedFixes", () => ({ setFailed: async (_: string, id: number, f: unknown) => { fake.log.push(`failed ${id} ${f}`); } }));
vi.mock("../../lib/fixes", () => ({ reloadHealth: async () => { fake.log.push("check mods"); } }));
vi.mock("../../ui/toast", () => ({ toast: (text: string) => { fake.log.push(text); } }));
vi.mock("./data", () => ({ madeStore: { change: (_: string, f: (l: FixMade[]) => FixMade[]) => { fake.list = f(fake.list); } } }));
const { sayVote } = await import("./votes");

const made = (over: Partial<Made> = {}) => ({ id: 7, vote: null, ...over }) as Made;
beforeEach(() => { fake.log = []; fake.fails = false; fake.list = [made()]; });

describe("what the player says about a fix", () => {
  it("shows before it's saved, and can be changed and taken back", async () => {
    expect(await sayVote("zzz", made(), true)).toBe(true);
    await sayVote("zzz", made({ vote: true }), false);
    await sayVote("zzz", made({ vote: false }), null);
    expect(fake.log).toEqual(["saved with true", "7 true", "saved with false", "7 false", "saved with null", "7 null"]);
  });

  it("puts the button back when it couldn't be kept", async () => {
    fake.fails = true;
    expect(await sayVote("zzz", made({ vote: false }), true)).toBe(false);
    expect([fake.list[0]!.vote, fake.log]).toEqual([false, ["saved with true", "the disk is full"]]);
  });

  it("offers the fix like any other again once it isn't said to fail any more", async () => {
    const failed = { entry: 7, modId: "a", fix: "hashes:3", mark: "", at: 1 };
    await sayVote("zzz", made({ vote: false, failed }), true);
    expect(fake.log.slice(2)).toEqual(["failed 7 null", "check mods"]);
    fake.log = [];
    await sayVote("zzz", made({ failed }), false);
    expect(fake.log).toEqual(["saved with false", "7 false"]);
  });
});
