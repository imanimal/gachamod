// The menu's page never hears the keys gachamod presses for the game, and always hears the player's.
import { describe, expect, it } from "vitest";
import { isForGame, pressesKeys } from "./gameKeys";

const CODES: Record<string, number> = { h: 72, ArrowUp: 38, Escape: 27, Control: 17, F10: 121, Tab: 9 };
const key = (key: string, isTrusted = true) => ({ key, keyCode: CODES[key] ?? 0, isTrusted });
const heard = (k: string, now?: number) => !isForGame(key(k), now);

describe("keys pressed for the game", () => {
  it("are the channel's, always", () => {
    for (const k of ["F13", "F19", "F20", "F24", "Clear"]) expect(heard(k)).toBe(false);
    for (const k of ["F1", "F7", "F10", "F12", "h", "ArrowUp", "Escape"]) expect(heard(k)).toBe(true);
  });
  it("are the toggle's own keys while it is pressed and a moment after, and no others", async () => {
    let end = () => {};
    const call = pressesKeys(new Promise<void>((r) => { end = r; }), [CODES.Control!, CODES.ArrowUp!]);
    expect([heard("ArrowUp"), heard("Control")]).toEqual([false, false]);
    // a player who picks and leaves, or types in the search
    expect([heard("Escape"), heard("Tab"), heard("h")]).toEqual([true, true, true]);
    // the buttons along the bottom press keys of the page's own
    expect(isForGame(key("ArrowUp", false))).toBe(false);
    end();
    await call;
    const now = performance.now();
    expect(heard("ArrowUp", now + 20)).toBe(false);
    expect(heard("ArrowUp", now + 400)).toBe(true);
  });
  it("stay dropped until the last call that presses them is done", async () => {
    let first = () => {}, second = () => {};
    const a = pressesKeys(new Promise<void>((r) => { first = r; }), [38]), b = pressesKeys(new Promise<void>((r) => { second = r; }), [38]);
    first();
    await a;
    expect(heard("ArrowUp", performance.now() + 400)).toBe(false);
    second();
    await b;
    expect(heard("ArrowUp", performance.now() + 400)).toBe(true);
  });
  it("end when the call fails, too", async () => {
    await pressesKeys(Promise.reject(new Error("no")), [27]).catch(() => {});
    expect(heard("Escape", performance.now() + 400)).toBe(true);
  });
});
