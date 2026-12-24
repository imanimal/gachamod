import { describe, expect, it } from "vitest";
import { unfoldIs } from "./unfoldIs";

describe("unfoldIs", () => {
  it("writes out the choices of the element a rule styles", () => {
    expect(unfoldIs(".page :is(.a, .b):hover")).toBe(".page .a:hover, .page .b:hover");
    expect(unfoldIs("& :is(.a, .b)::after")).toBe("& .a::after, & .b::after");
    expect(unfoldIs(":is(input, textarea)")).toBe("input, textarea");
    expect(unfoldIs(":is(.a, .b) + :is(.a, .b)")).toBe(":is(.a, .b) + .a, :is(.a, .b) + .b");
    expect(unfoldIs(`.x, .y > :is(.a[data-k="v, w"], .b:focus):not(.c)`)).toBe(`.x, .y > .a[data-k="v, w"]:not(.c), .y > .b:focus:not(.c)`);
  });

  it("leaves a rule alone where that would change what it weighs or means", () => {
    // :is() counts as its heaviest choice
    for (const s of [":is(.a, .b.c)", ":is(.a, input)", ":is(.a, .b > span)", ":is(.a, #b)", ":is(.a:not(.c), .b)", ".btn:is(.a, .b)", ":is(.a, .b).c", ".x:is(.a, .b) .c", ":is(.a)"]) {
      expect(unfoldIs(s)).toBe(s);
    }
  });
});
