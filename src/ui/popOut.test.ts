import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { popOut } from "./popOut";

// just enough of a page: one list of elements, with what popOut touches
class El {
  attrs = new Map<string, string>(); kids: El[] = []; styles = new Map<string, string>(); heard = new Map<string, (e: unknown) => void>();
  className = ""; inert = false; scrollTop = 0; page: El[] | null = null;
  style = { pointerEvents: "", setProperty: (k: string, v: string) => { this.styles.set(k, v); } };
  constructor(attrs: Record<string, string> = {}, kids: El[] = []) { for (const [k, v] of Object.entries(attrs)) this.attrs.set(k, v); this.kids = kids; }
  get isConnected() { return !!this.page; }
  cloneNode(): El { const c = new El(Object.fromEntries(this.attrs), this.kids.map((k) => k.cloneNode())); c.className = this.className; return c; }
  querySelectorAll(): El[] { return this.kids.flatMap((k) => [k, ...k.querySelectorAll()]); }
  setAttribute(k: string, v: string) { this.attrs.set(k, v); }
  removeAttribute(k: string) { this.attrs.delete(k); }
  addEventListener(k: string, f: (e: unknown) => void) { this.heard.set(k, f); }
  after(n: El) { n.page = this.page; this.page!.push(n); }
  remove() { if (this.page) { this.page.splice(this.page.indexOf(this), 1); this.page = null; } }
}
let page: El[], root: { classes: Set<string>; dataset: Record<string, string> }, asks: string;
const menu = () => { const m = new El({ role: "menu", id: "m", tabindex: "-1" }, [new El({ id: "a", name: "pick" })]); m.className = "popover"; m.page = page; page.push(m); return m; };
const close = (m: El) => { popOut(m as unknown as HTMLElement); m.remove(); };

beforeEach(() => {
  vi.useFakeTimers();
  page = []; root = { classes: new Set(), dataset: {} }; asks = "1";
  vi.stubGlobal("document", { documentElement: { classList: { contains: (c: string) => root.classes.has(c) }, dataset: root.dataset } });
  vi.stubGlobal("window", { setTimeout, clearTimeout });
  vi.stubGlobal("getComputedStyle", () => ({ getPropertyValue: (p: string) => (p === "--pop-out" ? asks : "x") }));
});
afterEach(() => { vi.runAllTimers(); vi.unstubAllGlobals(); vi.useRealTimers(); });

describe("the picture a closing menu leaves", () => {
  it("is only a picture", () => {
    close(menu());
    expect(page).toHaveLength(1);
    const c = page[0]!;
    expect([c.className, c.inert, c.style.pointerEvents, c.attrs.get("aria-hidden")]).toEqual(["pop-out", true, "none", "true"]);
    for (const n of [c, ...c.kids]) for (const a of ["id", "name", "role", "tabindex"]) expect(n.attrs.has(a)).toBe(false);
  });
  it("goes when its animation ends, not when one inside it does", () => {
    close(menu());
    const c = page[0]!;
    c.heard.get("animationend")!({ target: c.kids[0] });
    expect(page).toHaveLength(1);
    c.heard.get("animationend")!({ target: c });
    expect(page).toHaveLength(0);
  });
  it("goes after 200 ms when no animation ever ends", () => {
    close(menu());
    vi.advanceTimersByTime(199);
    expect(page).toHaveLength(1);
    vi.advanceTimersByTime(1);
    expect(page).toHaveLength(0);
  });
  it("makes room for the next one", () => {
    close(menu());
    close(menu());
    expect(page).toHaveLength(1);
  });
  it("isn't made in a theme that doesn't ask, with animations off, or over a game", () => {
    asks = ""; close(menu());
    asks = "1"; root.dataset.motion = "reduced"; close(menu());
    root.dataset.motion = "0"; close(menu());
    root.dataset.motion = "full"; root.classes.add("ov-window"); close(menu());
    expect(page).toHaveLength(0);
  });
});
