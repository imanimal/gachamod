// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import { describe, expect, it } from "vitest";
import { GATES, gateOf, selectorGate } from "./themeGate";

const fs = nodeFs as unknown as { readdirSync(dir: string, opts?: { recursive: true }): string[]; readFileSync(file: string, encoding: "utf8"): string };

describe("selectorGate", () => {
  it("finds the one theme a rule needs on its root", () => {
    expect(selectorGate(`[data-theme="zzz"]`)).toBe("zzz");
    expect(selectorGate(`[data-theme="gi"][data-scheme="light"] :is(.a, .b)::before`)).toBe("gi");
    expect(selectorGate(`:root[data-season][data-theme="ef"] .titlebar::after`)).toBe("ef");
    expect(selectorGate(`[data-theme="hsr"], [data-theme="hsr"] :is(.card, .tile)`)).toBe("hsr");
    expect(selectorGate(`html[data-theme="dot"]:is([data-motion="reduced"], [data-motion="0"]) .x`)).toBe("dot");
  });

  it("finds the animation switches", () => {
    expect(selectorGate(`html:is([data-motion="reduced"], [data-motion="0"]) :not(.backdrop, .backdrop *)`)).toBe("motion-off");
    expect(selectorGate(`html[data-motion-bg="off"] .a, html[data-motion-bg="off"] .b::before`)).toBe("bg-off");
    expect(selectorGate(`html[data-motion-scroll="off"] *`)).toBe("scroll-off");
    expect(selectorGate(`html:is([data-motion="reduced"], [data-motion="0"], [data-gpu="off"]) .cubeatar`)).toBeNull();
    expect(selectorGate(`html:not([data-motion="full"]) .cubeatar`)).toBeNull();
  });

  it("leaves out rules that also show without that theme", () => {
    expect(selectorGate(`:root, [data-theme="default"]`)).toBeNull();
    expect(selectorGate(`:is([data-theme="ef"], [data-theme="gi"]) .dl-list`)).toBeNull();
    expect(selectorGate(`:where(:root:not([data-theme="gi"])) .tp-conflict`)).toBeNull();
    expect(selectorGate(`:root[data-season]:not([data-theme="ef"]:not([data-full]))`)).toBeNull();
    expect(selectorGate(`[data-theme="gi"] .a, [data-theme="ww"] .a`)).toBeNull();
    expect(selectorGate(`.x [data-theme="gi"]`)).toBeNull();
    expect(selectorGate(`[data-theme]`)).toBeNull();
  });
});

describe("gateOf", () => {
  it("reads the query back however the browser writes it", () => {
    expect(gateOf("(min-width: 1px)")).toBe("default");
    expect(gateOf("(width >= 3px)")).toBe("gi");
    expect(gateOf("(min-width:11px)")).toBe("motion-off");
    expect(gateOf("(min-width: 900px)")).toBeNull();
    expect(gateOf("not all")).toBeNull();
  });

  it("knows every theme file, and no stylesheet uses a query that reads as a gate", () => {
    const themes = fs.readdirSync("src/styles/themes").filter((f) => f.endsWith(".css")).map((f) => f.replace(/(-\w+)?\.css$/, ""));
    expect([...new Set(themes)].sort()).toEqual(GATES.filter((g) => !g.endsWith("-off")).sort());
    const css = fs.readdirSync("src", { recursive: true }).filter((f) => f.endsWith(".css")).map((f) => fs.readFileSync(`src/${f}`, "utf8")).join("\n");
    for (const [, q] of css.matchAll(/@media\s*([^{]+)\{/g)) expect(gateOf(q!)).toBeNull();
  });
});
