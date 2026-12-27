// scripts/fix-votes.mjs: from the players' answers to curated/votes.json.
import { describe, expect, it } from "vitest";
import { count, DAY, MINUTE, write, type Answer } from "../../scripts/fix-votes.mjs";

const BELLE = "zzz/3.0/belle";
const who = (n: number) => n.toString(16).padStart(32, "0");
/** One answer a day for each player, so nobody looks like a flood. */
const say = (n: number, works: string, over: Partial<Answer> = {}): Answer => ({ voter: who(n), fix: BELLE, mod: null, file: null, works, at: 1_790_000_000 + n * 1000, ...over });
const many = (yes: number, no: number, over: Partial<Answer> = {}) => Array.from({ length: yes + no }, (_, i) => say(i, i < yes ? "yes" : "no", over));

describe("the count of the answers", () => {
  it("lists a fix from ten answers on", () => {
    expect(count([])).toEqual({});
    expect(count(many(9, 0))).toEqual({});
    expect(count(many(6, 4))).toEqual({ [BELLE]: { yes: 6, no: 4 } });
    expect(count(many(41, 4))).toEqual({ [BELLE]: { yes: 41, no: 4 } });
  });

  it("counts a mod by itself once it has ten of its own", () => {
    const list = [...many(3, 8, { mod: 531212, file: 5 }), ...many(0, 0), ...Array.from({ length: 9 }, (_, i) => say(100 + i, "yes", { mod: 7, file: 5 }))];
    expect(count(list)).toEqual({ [BELLE]: { yes: 12, no: 8 }, [`${BELLE}#531212`]: { yes: 3, no: 8 } });
  });

  it("takes each player's last answer for a fix on one version of a mod, in whatever order they come", () => {
    const at = 1_790_100_000, mine = (works: string, later: number, over: Partial<Answer> = {}) => say(0, works, { at: at + later, ...over });
    const rest = many(10, 0).slice(1);
    // twice the same, then changed, then changed back: one no
    expect(count([mine("no", 300), mine("yes", 0), ...rest, mine("yes", 0), mine("yes", 200)])).toEqual({ [BELLE]: { yes: 9, no: 1 } });
    // taken back: nine are left, which say nothing
    expect(count([mine("yes", 0), ...rest, mine("taken back", 100)])).toEqual({});
    // a newer file of the mod is another question
    expect(count([mine("no", 0, { mod: 7, file: 1 }), mine("yes", 100, { mod: 7, file: 2 }), ...rest])).toEqual({ [BELLE]: { yes: 10, no: 1 } });
  });

  it("leaves out installs that answer more than anybody can", () => {
    const flood = Array.from({ length: MINUTE + 1 }, (_, i) => say(900, "no", { fix: `zzz/3.0/x${i}`, at: 1_790_000_040 }));
    const slow = Array.from({ length: DAY + 1 }, (_, i) => say(901, "no", { mod: i + 1, at: Math.floor(1_790_000_000 / 86_400) * 86_400 + i * 60 }));
    // pressing one button back and forth is only odd
    const undecided = Array.from({ length: 20 }, (_, i) => say(902, i % 2 ? "no" : "yes", { at: 1_790_000_040 + i }));
    expect(count([...many(10, 0), ...flood, say(900, "no"), ...slow, ...undecided])).toEqual({ [BELLE]: { yes: 10, no: 1 } });
  });

  it("drops what isn't an answer, and writes a small sorted file", () => {
    const odd: Answer[] = [say(50, "maybe"), say(51, "no", { voter: "me" }), say(52, "no", { fix: "<script>" }), say(53, "no", { fix: `${BELLE}#5` }), say(54, "no", { fix: null }), say(55, "no", { at: NaN })];
    expect(count([...many(10, 0), ...odd])).toEqual({ [BELLE]: { yes: 10, no: 0 } });
    const text = write(count([...many(10, 0), ...many(0, 10, { fix: "gi/file/orfix" })]));
    expect(text).toBe('{\n  "gi/file/orfix": { "yes": 0, "no": 10 },\n  "zzz/3.0/belle": { "yes": 10, "no": 0 }\n}\n');
    expect(write({})).toBe("{}\n");
  });
});
