// What the window says for the backend, in the app's language: the words of the menu the game draws, and the sentence
// about another app's key.
import { beforeAll, describe, expect, it, vi } from "vitest";
// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import type { AppKeyClash } from "../../lib/api";

const fs = nodeFs as unknown as { readFileSync(file: URL, encoding: "utf8"): string };
const clash = (over: Partial<AppKeyClash>): AppKeyClash => ({
  id: "medal|F7", app: "Medal", appId: "medal", does: "takes a screenshot", key: "F7", byDefault: false,
  menuGames: ["zzz"], keyListGames: [], profile: false, suggestion: "F9", otherKey: null, otherNeeds: null, ...over,
});

let words: typeof import("./menuWords");
let keys: typeof import("./otherKeys");
const load = async (lang: string) => {
  vi.stubGlobal("localStorage", { getItem: (k: string) => (k === "gm.lang" ? lang : null), setItem: () => {}, removeItem: () => {} });
  vi.resetModules();
  [words, keys] = await Promise.all([import("./menuWords"), import("./otherKeys")]);
};

describe("in English", () => {
  beforeAll(() => load("en"));

  // a name the backend doesn't know would leave its word in English
  it("names every word the game's menu draws, as the backend has it", () => {
    const rust = fs.readFileSync(new URL("../../../crates/gacha-core/src/live/menu.rs", import.meta.url), "utf8").replaceAll("\r\n", "\n");
    const fields = [...rust.split("pub(crate) struct Words {\n")[1]!.split("\n}")[0]!.matchAll(/pub (\w+): String/g)].map((m) => m[1]!.replace(/_(\w)/g, (_, c: string) => c.toUpperCase()));
    expect(fields.length).toBeGreaterThan(10);
    expect(Object.keys(words.menuWords()).sort()).toEqual(fields.sort());
    for (const [name, word] of Object.entries(words.menuWords())) expect(rust, name).toContain(`"${word}".into()`);
  });

  it("says which key clashes and what it does", () => {
    expect(keys.clashText(clash({}))).toBe("Medal takes a screenshot on F7.");
    expect(keys.clashText(clash({ byDefault: true }))).toBe("Medal takes a screenshot on F7 by default.");
    expect(keys.clashAsk(clash({ menuGames: ["zzz", "gi"] }))).toBe("Medal takes a screenshot on F7. gachamod's skin menu in the game opens with the same key.");
    expect(keys.clashAsk(clash({ menuGames: [], keyListGames: ["zzz", "gi"] }))).toBe("Medal takes a screenshot on F7. gachamod's key list in the game opens with the same key.");
    expect(keys.clashAsk(clash({ keyListGames: ["gi"] }))).toBe("Medal takes a screenshot on F7. gachamod's skin menu and key list in the game open with the same key.");
    expect(keys.clashAsk(clash({ menuGames: [], profile: true }))).toBe("Medal takes a screenshot on F7. The same key switches a profile in gachamod.");
  });
});

describe("in Japanese", () => {
  beforeAll(() => load("ja"));

  it("leaves no English in either", () => {
    const said = [...Object.values(words.menuWords()), keys.clashText(clash({})), ...[{}, { menuGames: [], keyListGames: ["zzz", "gi"] }, { keyListGames: ["gi"] }, { menuGames: [] }].map((o) => keys.clashAsk(clash({ ...o, byDefault: true } as Partial<AppKeyClash>)))];
    for (const s of said) expect(s.replace(/Medal|gachamod|F7|MOD|\{n\}/g, "")).not.toMatch(/[a-z]/i);
  });
});
