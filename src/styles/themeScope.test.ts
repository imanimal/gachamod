import { describe, expect, it } from "vitest";
import { scopeSelector, UBER_FILTER as F } from "./themeScope";

describe("scopeSelector", () => {
  it("filters the element each selector styles", () => {
    expect(scopeSelector(`[data-theme="zzz"] .gb-card`)).toBe(`[data-theme="zzz"] .gb-card${F}`);
    expect(scopeSelector(".a > .b:hover")).toBe(`.a > .b:hover${F}`);
    expect(scopeSelector(".a, .b ~ .c")).toBe(`.a${F}, .b ~ .c${F}`);
    expect(scopeSelector(".b &")).toBe(".b &");
    // the theme's root is never inside a creator page
    expect(scopeSelector(`[data-theme="zzz"][data-scheme="light"]`)).toBe(`[data-theme="zzz"][data-scheme="light"]`);
    expect(scopeSelector(`html[data-theme="zzz"]`)).toBe(`html[data-theme="zzz"]`);
  });

  it("keeps pseudo-elements last", () => {
    expect(scopeSelector(".gb-card-img::after")).toBe(`.gb-card-img${F}::after`);
    expect(scopeSelector(".x::-webkit-scrollbar-thumb:hover")).toBe(`.x${F}::-webkit-scrollbar-thumb:hover`);
    expect(scopeSelector(".x:before")).toBe(`.x${F}:before`);
    expect(scopeSelector("::selection")).toBe(`${F}::selection`);
  });

  it("reads through brackets, parentheses and strings", () => {
    expect(scopeSelector(`.btn:has(> .i):not(.dialog .btn, .menu .btn)`)).toBe(`.btn:has(> .i):not(.dialog .btn, .menu .btn)${F}`);
    expect(scopeSelector(`[title="a, b > c"] .x`)).toBe(`[title="a, b > c"] .x${F}`);
    expect(scopeSelector(`.a :is(.b, .c)::after`)).toBe(`.a :is(.b, .c)${F}::after`);
  });
});
