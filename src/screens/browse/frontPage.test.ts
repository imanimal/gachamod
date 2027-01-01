// Tests for Browse's first page: which listing it is, that a new one moves nothing, that it is kept and read ahead, and that it
// doesn't stand in line behind the rest of the app (20 s of "Asking GameBanana for mods" at a start, 2026-12-31).
import { afterEach, describe, expect, it, vi } from "vitest";
import { keepFront, keptFront, listMods, modPage, type GbCard } from "../../lib/gamebanana";
import { inPlace, isFront } from "./frontPage";
import { DEFAULTS } from "./state";

const card = (id: number, likes = 0) => ({ id, name: `Mod ${id}`, likes, submitter: { id: 1, name: "Somebody" } }) as unknown as GbCard;
const plain = { sort: DEFAULTS.sort, kind: null, categoryId: null, other: null, search: "", hq: false, followed: null };
const tick = () => new Promise((r) => setTimeout(r, 0));
/** A GameBanana that answers when told to. */
function held() {
  const asked: Array<{ url: string; answer: (ids?: number[]) => Promise<void> }> = [];
  vi.stubGlobal("fetch", (url: string) => new Promise((res) => {
    asked.push({ url, answer: async (ids = []) => {
      res({ ok: true, status: 200, json: async () => ({ _aMetadata: { _nRecordCount: 500 }, _aRecords: ids.map((id) => ({ _idRow: id, _sName: `Mod ${id}`, _sModelName: "Mod", _sProfileUrl: `https://gamebanana.com/mods/${id}` })) }) });
      await tick();
    } });
  }));
  return { asked, feed: () => asked.filter((a) => a.url.includes("Subfeed")) };
}
afterEach(() => { vi.unstubAllGlobals(); });

describe("isFront", () => {
  it("is the plain list only", () => {
    expect(isFront(plain)).toBe(true);
    for (const more of [{ sort: "newest" }, { kind: "ui" }, { categoryId: 5 }, { other: {} }, { search: "ellen" }, { hq: true }, { followed: [] }]) expect(isFront({ ...plain, ...more })).toBe(false);
  });
});

describe("inPlace", () => {
  it("keeps every card where it was, with GameBanana's new numbers, and puts new mods after them", () => {
    const now = [card(9), card(2, 50), card(1, 40)];
    const out = inPlace([card(1), card(2), card(3)], now);
    expect(out.map((c) => c.id)).toEqual([1, 2, 3, 9]);
    expect(out.map((c) => c.likes)).toEqual([40, 50, 0, 0]);
  });
});

describe("the kept first page", () => {
  it("comes back after a start, without an empty list taking its place", async () => {
    const kept = new Map<string, string>();
    vi.stubGlobal("localStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) });
    keepFront(77, { items: Array.from({ length: 80 }, (_, i) => card(i + 1)), pinned: [card(900)] });
    keepFront(77, { items: [], pinned: [] });
    expect([...kept.keys()]).toEqual(["gm.gb.front.77"]);
    vi.resetModules();
    const anew = await import("../../lib/gamebanana");
    expect(anew.keptFront(77)?.items).toHaveLength(50);
    expect(anew.keptFront(77)?.pinned.map((c) => c.id)).toEqual([900]);
    expect(anew.keptFront(78)).toBeNull();
    expect(keptFront(78)).toBeNull();
  });
});

describe("asking for the first page", () => {
  it("goes before everything that waits, and the rest still keeps to four at once", async () => {
    const gb = held();
    const others = Array.from({ length: 9 }, (_, i) => modPage(7000 + i).catch(() => null));
    await tick();
    expect(gb.asked).toHaveLength(4);
    const list = listMods({ gbGameId: 501, page: 1, perPage: 50, sort: "ripe" });
    await tick();
    expect(gb.feed()).toHaveLength(4);
    expect(gb.asked).toHaveLength(8);
    for (const a of gb.feed()) await a.answer([Number(/_nPage=(\d+)/.exec(a.url)![1])]);
    expect((await list).items.map((c) => c.id)).toEqual([1, 2, 3, 4]);
    expect(gb.asked).toHaveLength(8);
    for (let i = 0; i < gb.asked.length; i++) await gb.asked[i]!.answer();
    await Promise.all(others);
    expect(gb.asked).toHaveLength(13);
  });

  it("shows what has come from the top on, and asks once for two that want it", async () => {
    const gb = held(), told: number[][] = [], gone = new AbortController();
    const list = listMods({ gbGameId: 502, page: 1, perPage: 50, sort: "ripe", onPart: (l) => told.push(l.map((c) => c.id)) });
    const other = listMods({ gbGameId: 502, page: 1, perPage: 50, sort: "ripe", signal: gone.signal }).catch((e: Error) => e.name);
    await tick();
    expect(gb.feed()).toHaveLength(4);
    gone.abort();
    const page = (n: number) => gb.feed().find((a) => a.url.includes(`_nPage=${n}&`))!;
    await page(2).answer([20, 21]);
    expect(told).toEqual([]);
    await page(1).answer([10, 20]);
    expect(told).toEqual([[10, 20, 21]]);
    await page(4).answer([40]);
    await page(3).answer([30]);
    expect(told).toEqual([[10, 20, 21]]);
    expect((await list).items.map((c) => c.id)).toEqual([10, 20, 21, 30, 40]);
    expect(await other).toBe("AbortError");
  });
});
