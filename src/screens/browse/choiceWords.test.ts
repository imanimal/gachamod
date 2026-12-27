import { describe, expect, it } from "vitest";
import type { QueueItem } from "../../lib/api";
import { choiceButton, choiceKind, choiceLine, choiceShort, choiceWords } from "./choiceWords";

const parts = (...groups: Array<number | undefined>) => ({ candidates: groups.map((group) => ({ group })) });

describe("a download that waits for a choice", () => {
  it("says one where only one can go in", () => {
    expect(choiceWords("Coat", { ...parts(undefined, undefined, undefined), looks: true })).toBe("Coat has 3 versions. Pick one");
    expect(choiceWords("Coat", parts(2, 2))).toBe("Coat has 2 versions. Pick one");
  });
  it("says parts where several can", () => {
    expect(choiceWords("Coat", parts(undefined, undefined))).toBe("Coat has 2 parts. Pick what to install");
    // a coat in two versions and a sword in three, or a coat in two and a hat for both
    expect(choiceKind(parts(0, 0, 3, 3, 3))).toBe("parts");
    expect(choiceKind(parts(0, 0, undefined))).toBe("parts");
  });
  it("asks for the mod where the files go into one", () => {
    expect(choiceWords("Coat fix", { ...parts(undefined), home: true })).toBe("Which of your mods is Coat fix for?");
    expect([choiceButton("mod"), choiceButton("one"), choiceButton("parts")]).toEqual(["Pick the mod", "Pick a version", "Pick parts"]);
  });
  it("leaves the name out where it stands above", () => {
    expect([choiceShort(parts(2, 2)), choiceShort(parts(undefined, undefined)), choiceShort({ ...parts(undefined), home: true })]).toEqual(["2 versions. Pick one", "2 parts. Pick what to install", "Pick which of your mods this is for"]);
  });
  it("names the mod, or the file of one without a name", () => {
    const row = (name: string | null, fileName: string) => ({ state: "needsChoice", ...parts(undefined, undefined), req: { fileName, meta: { name } } }) as unknown as Extract<QueueItem, { state: "needsChoice" }>;
    expect(choiceLine(row("Coat", "coat.zip"))).toBe("Coat has 2 parts. Pick what to install");
    expect(choiceLine(row(null, "coat.zip"))).toBe("coat.zip has 2 parts. Pick what to install");
  });
});
