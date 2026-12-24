import { describe, expect, it } from "vitest";
import { follow } from "./followScreen";

const at = (o: Partial<Parameters<typeof follow>[0]>) => follow({ touched: true, swapped: false, first: false, held: false, ...o });

describe("who is on screen, once the menu is open", () => {
  // the owner's case: a click in the second before the game answered left Norma on top with Belle on screen
  it("puts them on top with the game's first answer, whatever the player did meanwhile", () => {
    expect(at({ first: true })).toBe("order");
    expect(at({ first: true, held: true })).toBe("order");
  });
  it("keeps the list still under the player after that", () => {
    expect(at({})).toBe("stay");
    expect(at({ swapped: true, held: true })).toBe("stay");
  });
  it("goes along when the player swaps characters", () => { expect(at({ swapped: true })).toBe("go"); });
  it("follows every answer while the player hasn't moved", () => { expect(at({ touched: false, held: true })).toBe("order"); });
});
