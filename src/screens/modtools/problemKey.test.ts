import { describe, expect, it } from "vitest";
import type { Problem } from "../../lib/api";
import { keptAs, problemKey } from "./problemKey";

const p = (detail: string, kind = "missing_file", ini: string | null = "Coat.ini") => ({ kind, ini, detail }) as Pick<Problem, "kind" | "ini" | "detail">;

describe("an ignored problem", () => {
  it("stays ignored when gachamod words it another way", () => {
    const old = "missing_file|Coat.ini|Coat.ini needs Textures/Face.dds, which isn't in the mod folder";
    expect(keptAs(old)).toBe(problemKey(p("Coat.ini needs Textures/Face.dds, which isn't in the mod folder, so that part can look wrong in game.")));
    expect(keptAs("library|a.ini|Uses RabbitFX, which isn't installed")).toBe(problemKey(p("Needs RabbitFX, and it isn't here", "library", "a.ini")));
    expect(keptAs(problemKey(p("The mod still points to an old Body (0843477b)")))).toBe(problemKey(p("Uses a hash from before: 0843477b")));
  });
  it("shows again when something else is wrong", () => {
    const old = "missing_file|Coat.ini|Coat.ini needs Textures/Face.dds, which isn't in the mod folder";
    expect(keptAs(old)).not.toBe(problemKey(p("Coat.ini needs Textures/Hair.dds, which isn't in the mod folder")));
    expect(keptAs("library|a.ini|Uses RabbitFX, which isn't installed")).not.toBe(problemKey(p("Uses ORFix, which isn't installed", "library", "a.ini")));
    expect(keptAs(old)).not.toBe(problemKey(p("Coat.ini needs Textures/Face.dds", "missing_file", "Dress.ini")));
  });
});
