import { afterEach, describe, expect, it } from "vitest";
import { editionsOf, onAskEdition, rightEdition, sameEdition } from "./editions";
import type { GbFile, GbMod } from "./gamebanana";

const file = (id: number, name: string, added: number, more: Partial<GbFile> = {}) => ({ id, name, added, archived: false, flagged: false, size: 1, description: "", downloads: 0, ...more }) as GbFile;
// the files of 756981 on 2026-12-26
const MAIN = file(1941307, "sp_dualsense_v13.zip", 1797578999), STAY = file(1945043, "sp_dualsense_v131_safe.zip", 1797788163), ICONS = file(1945042, "sp_ps5_iconsonly_v131.zip", 1797788163);
const page = (files: GbFile[], id = 756981) => ({ id, name: "Native PS5/4 Controller", files }) as GbMod;
const had = (fileName: string | null, modId = 756981) => ({ modId, fileName });

afterEach(() => onAskEdition(null));

describe("editions", () => {
  it("has each file under its own edition, the newest one", () => {
    const newer = file(2, "sp_dualsense_v14.zip", 1797900000);
    expect(editionsOf(page([STAY, ICONS, MAIN, newer])).map((e) => e.file.id)).toEqual([STAY.id, 2, ICONS.id]);
    expect(editionsOf(page([STAY, { ...ICONS, archived: true }])).map((e) => e.file.id)).toEqual([STAY.id]);
    expect(editionsOf(page([MAIN], 5))).toEqual([]);
  });
  it("takes a newer file of another edition for no update", () => {
    expect(sameEdition(had(MAIN.name), STAY.name)).toBe(false);
    expect(sameEdition(had(MAIN.name), "sp_dualsense_v14.zip")).toBe(true);
    expect(sameEdition(had(null), STAY.name)).toBe(true);
    expect(sameEdition(had(MAIN.name, 5), STAY.name)).toBe(true);
    expect(sameEdition(null, STAY.name)).toBe(true);
  });
  it("asks for a new mod, and stays with the edition of an update", async () => {
    let asked = 0;
    const p = page([STAY, ICONS, MAIN]);
    onAskEdition(async (_, of) => { asked++; return of[2]!.file; });
    expect((await rightEdition(p, STAY)).id).toBe(ICONS.id);
    expect((await rightEdition(p, STAY, "sp_dualsense_v12.zip")).id).toBe(MAIN.id);
    expect(asked).toBe(1);
    expect((await rightEdition(page([MAIN], 5), MAIN)).id).toBe(MAIN.id);
    expect((await rightEdition(page([STAY]), STAY)).id).toBe(STAY.id);
    expect(asked).toBe(1);
  });
});
