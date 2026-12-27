import { describe, expect, it, vi } from "vitest";
import type { GbCard } from "../../lib/gamebanana";

vi.mock("../../lib/api", () => ({ library: {}, fileUrl: (x: string) => x }));
vi.mock("../library/data", () => ({ publish: () => {} }));
vi.mock("../settings/automatic", () => ({ modUpdateCheckPref: { get: () => false, ready: Promise.resolve() } }));
vi.mock("./state", () => ({ libIndexNow: () => ({ loose: [] }) }));
vi.mock("../../lib/store", () => ({ allGames: () => [], currentGame: () => null, emitApp: () => {}, go: () => {} }));
vi.mock("../../lib/history", () => ({ record: () => {} }));
vi.mock("../../lib/gamebanana", () => ({ characterList: async () => [], isAbort: () => false, listMods: async () => ({ items: [] }), lookForUpdates: async () => ({ ids: [] }) }));
const { sureOf } = await import("./findPage");

const mod = (name: string, character: string | null = "Ellen Joe") => ({ id: name, name, folder: name, character });
const hit = (id: number, name: string, is: "same" | "near" = "same", character: string | null = "Ellen Joe") => ({ card: { id, name, character } as GbCard, is, off: 0 });

describe("sureOf: which page a mod is linked to by itself", () => {
  it("the one with its picture and its name", () => expect(sureOf(mod("Bakery Ellen"), [hit(1, "Bakery-Ellen (+NSFW)"), hit(2, "Ellen in Evelyn outfit", "near")])?.id).toBe(1));
  it("the one with its picture and its character", () => expect(sureOf(mod("my favourite"), [hit(1, "Bakery-Ellen")])?.id).toBe(1));
  it("not one whose picture is only close", () => expect(sureOf(mod("Bakery Ellen"), [hit(1, "Bakery-Ellen", "near")])).toBeNull());
  it("not one of another character with another name", () => expect(sureOf(mod("my favourite", "Jane Doe"), [hit(1, "Bakery-Ellen")])).toBeNull());
  it("not one of a mod nobody knows the character of, with another name", () => expect(sureOf(mod("my favourite", null), [hit(1, "Bakery-Ellen")])).toBeNull());
  it("not one of two pages with the picture that only the character fits", () => expect(sureOf(mod("my favourite"), [hit(1, "Bakery-Ellen"), hit(2, "Bakery-Ellen (Campus)")])).toBeNull());
  it("not one of two that the name fits", () => expect(sureOf(mod("Bakery Ellen"), [hit(1, "Bakery-Ellen"), hit(2, "Bakery-Ellen (Campus)")])).toBeNull());
  it("the named one of two pages with the picture", () => expect(sureOf(mod("Bakery Ellen"), [hit(1, "Bakery-Ellen"), hit(2, "Shark waitress")])?.id).toBe(1));
});
