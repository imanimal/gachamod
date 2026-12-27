// The order the player drags the games into (store.ts setGameOrder): kept, followed by the whole list, and safe for games it
// doesn't know.
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { GameState } from "./api";

let kept: Map<string, string>;
const game = (id: string, shown = true) => ({ id, name: id, shown, modCount: 0, enabledCount: 0 } as unknown as GameState);
const backend = () => ["gi", "hsr", "zzz", "ww", "nte"].map((id) => game(id, id !== "ww"));
/** A start of the app with what the last one kept. */
async function start(list = backend()) {
  vi.resetModules();
  const s = await import("./store");
  s.setGames(list);
  return { ...s, ids: () => s.allGames().map((g) => g.id).join() };
}
beforeEach(() => {
  kept = new Map();
  vi.stubGlobal("localStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v), removeItem: (k: string) => void kept.delete(k) });
});

describe("the player's order of games", () => {
  it("is the backend's until something is dragged, and stays after a new start", async () => {
    const a = await start();
    expect(a.ids()).toBe("gi,hsr,zzz,ww,nte");
    a.setGameOrder(["nte", "gi", "hsr", "zzz"]);
    expect(a.ids()).toBe("nte,gi,hsr,ww,zzz");
    a.setGames(backend());
    expect(a.ids()).toBe("nte,gi,hsr,ww,zzz");
    expect((await start()).ids()).toBe("nte,gi,hsr,ww,zzz");
  });

  it("moves only the ones it is given: the icons beside the open game", async () => {
    const a = await start();
    a.setGameOrder(["nte", "hsr"]);
    expect(a.ids()).toBe("gi,nte,zzz,ww,hsr");
  });

  it("puts a game it doesn't name after the others and forgets nothing for one that went", async () => {
    (await start()).setGameOrder(["zzz", "gi", "hsr", "ww", "nte"]);
    expect((await start([...backend(), game("ef")])).ids()).toBe("zzz,gi,hsr,ww,nte,ef");
    expect((await start(backend().filter((g) => g.id !== "gi"))).ids()).toBe("zzz,hsr,ww,nte");
    expect((await start()).ids()).toBe("zzz,gi,hsr,ww,nte");
  });

  it("reads a damaged entry as none", async () => {
    for (const v of ["{", "5", "null", '[1,{"a":2}]']) { kept.set("gm.gameOrder", v); expect((await start()).ids(), v).toBe("gi,hsr,zzz,ww,nte"); }
  });
});
