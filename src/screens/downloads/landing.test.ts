// The end of an install as every control shows it, against the demo backend: from Installing straight to how it stays.
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import type { ModEntry, QueueRequest } from "../../lib/api";

vi.useFakeTimers();
const kept = new Map<string, string>();
vi.stubGlobal("localStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); }, removeItem: (k: string) => { kept.delete(k); } });
const fetch = async () => { throw new Error("no network in tests"); };
vi.stubGlobal("fetch", fetch);
vi.stubGlobal("window", Object.assign(new EventTarget(), { location: { hash: "", search: "", pathname: "/" }, setTimeout, clearTimeout, setInterval, clearInterval, fetch, matchMedia: () => ({ matches: false, addEventListener: () => {} }) }));
vi.mock("../../ui/toast", async (real) => ({ ...await real<object>(), toast: () => 1, retoast: () => true, dismissToast: () => {} }));
vi.mock("../../splash/splash", () => ({ splashOver: Promise.resolve(), openingOver: () => true, appReady: () => {} }));
// no part to pick and no variants
const random = Math.random;
vi.spyOn(Math, "random").mockImplementation(() => .3 + random() * .7);

const { installDemo } = await import("../../lib/demo");
const { app, library, queue } = await import("../../lib/api");
const { activeFor } = await import("../browse/cardQueue");
const { quickAction } = await import("../browse/quickAction");
const { libIndexNow } = await import("../browse/state");
const { getQueue, subscribeQueue } = await import("../browse/useQueue");
const { afterInstall } = await import("../library/afterInstall");
const { watchDownloadNews } = await import("./news");

const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);
const add = (n: number, more: object = {}) => queue.add({ game: "zzz", gbModId: n, fileId: n * 10, url: "", fileName: `${n}.zip`, size: 1 << 20, meta: { name: `Mod ${n}`, character: "Ellen Joe", source: { modId: n, fileId: n * 10 }, ...more } } as unknown as QueueRequest);
/** What a card's button and the mod's own switch say, one after the other. */
const saw: string[] = [];
let page = 0;
/** One the window never turns on. */
const NEVER = 9002;
function look() {
  const q = activeFor(getQueue().items, "zzz", page), lib = libIndexNow("zzz"), have = lib.byMod.get(page);
  const now = `${q?.state ?? quickAction("zzz", page, lib, q).text}${have ? have.some((m: ModEntry) => m.enabled) ? ", on" : ", off" : ""}`;
  if (saw[saw.length - 1] !== now && q?.state !== "waiting") saw.push(now);
}

describe("the end of an install", () => {
  beforeAll(async () => {
    installDemo();
    watchDownloadNews();
    subscribeQueue(look);
    // as the window does it (App.tsx)
    void app.onToast((p) => { if (page !== NEVER && p.open && p.installed?.length) void afterInstall(p.text, p.open.game, p.installed); });
    libIndexNow("zzz");
    vi.advanceTimersByTime(0);
    await pass(100);
  });
  beforeEach(() => { saw.length = 0; });
  // the library here is asked in between too, as a redraw would
  const watch = async () => { for (let n = 0; n < 1200; n++) { await pass(10); look(); } };

  it("goes from installing to on, with nothing in between", async () => {
    page = 9001;
    look();
    await add(page);
    await watch();
    expect(saw).toEqual(["Install", "downloading", "installing", "Show in Mods, on"]);
    expect(getQueue().items.find((i) => i.req.gbModId === page)!.state).toBe("done");
  });

  it("keeps the copy that is in on its page while another file replaces it", async () => {
    page = 9001;
    const mod = (await library.list("zzz")).find((m) => m.source?.modId === page)!;
    await add(page, { replaces: mod.id, source: { modId: page, fileId: 5 } });
    await watch();
    expect(saw.every((s) => s.endsWith(", on"))).toBe(true);
    expect(saw[saw.length - 1]).toBe("Show in Mods, on");
  });

  it("doesn't wait for good", async () => {
    page = NEVER;
    await add(page);
    await watch();
    expect(saw[saw.length - 1]).toBe("installing");
    await watch();
    await watch();
    expect(saw.slice(-2)).toEqual(["installing", "Show in Mods, off"]);
  });
});
