import { expect, it, vi } from "vitest";

const log: string[] = [];
vi.mock("../../lib/api", () => ({ errorEnglish: (e: unknown) => String((e as Error).message ?? e), report: { log: async (l: Array<{ text: string }>) => { log.push(...l.map((x) => x.text.replace(/\(\d+ ms\)/, "(ms)"))); } } }));
const { lastSwitch, linesSince, noted } = await import("./lastSwitch");

it("keeps the last switch and logs how it went, also when it failed", async () => {
  await noted({ game: "zzz", kind: "skin", modId: "a" }, "Ellen Joe to Maid", async () => 1, () => "sent");
  await expect(noted({ game: "zzz", kind: "toggle", modId: "b", row: "r" }, "Maid, Jacket", async () => { throw new Error("The game is closed"); }, () => "")).rejects.toThrow();
  expect(log).toEqual(["zzz: F7, Ellen Joe to Maid: sent (ms)", "zzz: F7, Maid, Jacket: The game is closed (ms)"]);
  expect(lastSwitch("zzz")).toMatchObject({ kind: "toggle", modId: "b", row: "r" });
  expect(lastSwitch("gi")).toBeNull();
});

it("a report takes the game's lines from the switch on, without the name of the Windows account", () => {
  const at = new Date(2026, 11, 26, 9, 5, 7).getTime();
  const text = [
    "2026-12-26 09:05:06 info  zzz: F7, an older switch",
    "2026-12-26 09:05:07 info  zzz: F7, Ellen Joe to Maid: sent (12 ms)",
    "2026-12-26 09:05:08 info  Signed in as somebody",
    "2026-12-26 09:05:08 warn  zzz missed 1 pick(s), pressing them again",
    "2026-12-26 09:05:08 warn  zzzz: not this game",
    "2026-12-26 09:05:09 error zzz: couldn't write C:\\Users\\Some Body\\XXMI\\live.ini",
    "    a second line of something",
  ].join("\r\n");
  expect(linesSince(text, "zzz", at)).toEqual([
    "2026-12-26 09:05:07 info  zzz: F7, Ellen Joe to Maid: sent (12 ms)",
    "2026-12-26 09:05:08 warn  zzz missed 1 pick(s), pressing them again",
    "2026-12-26 09:05:09 error zzz: couldn't write %USERPROFILE%\\XXMI\\live.ini",
  ]);
});
