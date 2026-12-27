// The connection goes with a queue full of downloads, and Pause, against the demo backend (`?offline`): one message for all of them, every
// row waits, and all go on by themselves.
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import type { QueueRequest } from "../../lib/api";

vi.useFakeTimers();
const kept = new Map<string, string>();
vi.stubGlobal("localStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); }, removeItem: (k: string) => { kept.delete(k); } });
const fetch = async () => { throw new Error("no network in tests"); };
vi.stubGlobal("fetch", fetch);
const location = { hash: "", search: "?offline&left", pathname: "/" };
vi.stubGlobal("location", location);
vi.stubGlobal("window", Object.assign(new EventTarget(), { location, setTimeout, clearTimeout, setInterval, clearInterval, fetch, matchMedia: () => ({ matches: false, addEventListener: () => {} }) }));
const { said, gone } = vi.hoisted(() => ({ said: [] as string[], gone: [] as number[] }));
vi.mock("../../ui/toast", async (real) => ({ ...await real<object>(), toast: (text: string, _bad: unknown, action?: { label: string }) => said.push(`${text} [${action?.label}]`), retoast: () => true, dismissToast: (id: number) => { gone.push(id); } }));
vi.mock("../../splash/splash", () => ({ splashOver: Promise.resolve(), openingOver: () => true, appReady: () => {} }));

const { installDemo } = await import("../../lib/demo");
const { queue } = await import("../../lib/api");
const { getQueue } = await import("../browse/useQueue");
const { go } = await import("../../lib/store");
const { watchDownloadNews } = await import("./news");

const add = (n: number) => queue.add({ game: "zzz", gbModId: n, fileId: n, url: "", fileName: `${n}.zip`, size: 30 << 20, meta: { name: `Mod ${n}` } } as QueueRequest);
const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);

describe("downloads that wait", () => {
  let stop = () => {};
  beforeAll(async () => { installDemo(); stop = watchDownloadNews(); await pass(10); });
  afterAll(() => { stop(); vi.useRealTimers(); });

  it("says once that the last time's downloads go on", () => {
    expect(said.splice(0)).toEqual(["3 downloads go on from last time [Show]"]);
  });

  it("says once for all of them that the connection is gone, and they go on when it's back", async () => {
    for (let n = 101; n <= 105; n++) await add(n);
    await pass(8000);
    const rows = getQueue().items;
    expect(rows.filter((i) => i.offline).length).toBe(rows.length);
    expect(rows.every((i) => i.state === "waiting")).toBe(true);
    expect(said.splice(0)).toEqual(["No connection to GameBanana. The downloads go on by themselves when it's back [Show]"]);
    // its rows say so on Downloads
    expect(gone).toEqual([]);
    vi.stubGlobal("document", { querySelector: () => null });
    go("downloads");
    expect(gone.length).toBeGreaterThan(0);
    go("home");
    await queue.retry(rows[0]!.id);
    await pass(200);
    expect(getQueue().items.some((i) => i.offline)).toBe(false);
    await pass(60_000);
    expect(getQueue().items.every((i) => i.state === "done" || i.state === "needsChoice")).toBe(true);
  });

  it("keeps what is here of a paused download, and nothing but Resume starts it", async () => {
    const { id } = await add(200);
    await pass(1500);
    const row = () => getQueue().items.find((i) => i.id === id)!;
    await queue.pause([id]);
    await pass(10);
    const at = row().paused!.received;
    expect(at).toBeGreaterThan(0);
    expect(getQueue().summary.waiting).toBe(0);
    await pass(20_000);
    expect(row()).toMatchObject({ state: "waiting", paused: { received: at } });
    await queue.resume([id]);
    await pass(300);
    const now = row();
    expect(now.state === "downloading" && now.received).toBeGreaterThanOrEqual(at);
  });
});
