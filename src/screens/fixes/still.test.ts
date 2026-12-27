// The cards of Mods > Problems while a fix runs: a second press must find the card it was meant for.
import { describe, expect, it } from "vitest";
import { inPlace } from "./still";

const cards = (...ids: string[]) => ids.map((id) => ({ id, says: "before" }));
describe("the cards while somebody works on them", () => {
  it("keep their places, say what is left, and a solved one stays until the list sorts", () => {
    const now = [{ id: "new", says: "now" }, { id: "c", says: "now" }, { id: "a", says: "now" }];
    const { list, gone } = inPlace(cards("a", "b", "c"), now);
    expect(list).toEqual([{ id: "a", says: "now" }, { id: "b", says: "before" }, { id: "c", says: "now" }, { id: "new", says: "now" }]);
    expect([...gone]).toEqual(["b"]);
    // Undo meanwhile brings it back in its place
    expect(inPlace(list, [...now, { id: "b", says: "now" }]).gone.size).toBe(0);
  });
  it("say what they said before for as long as the fix works on them", () => {
    const { list, gone } = inPlace(cards("a", "b"), [{ id: "b", says: "now" }, { id: "a", says: "now" }], new Set(["a"]));
    expect(list.map((c) => [c.id, c.says])).toEqual([["a", "before"], ["b", "now"]]);
    expect(gone.size).toBe(0);
  });
});
