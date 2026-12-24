import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import type { NumpadMove } from "../lib/api";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {}, removeItem: () => {} });
vi.stubGlobal("window", Object.assign(new EventTarget(), { location: { hash: "", search: "", pathname: "/" }, setTimeout, clearTimeout, matchMedia: () => ({ matches: false, addEventListener: () => {} }) }));

const { NumpadKeys, NumpadLine } = await import("./KeyEditor");

const move = (section: string, field: string, label: string, to: string | null): NumpadMove => ({ ini: "a.ini", section, field, index: 0, label, to });
const moves = [move("KeyHair", "key", "Num 1", "Ctrl+F8"), move("KeyHair", "back", "Num 2", "Ctrl+F9"), move("KeyHat", "key", "Num 3", null)];
const nothing = () => {};
const line = (shown: boolean, list = moves) => renderToStaticMarkup(createElement(NumpadLine,
  { moves: list, shown, busy: false, disabled: false, onShow: nothing, onCancel: nothing, onMove: nothing, onKeep: nothing }));

describe("number pad keys in a mod's key list", () => {
  it("counts toggles and offers to move them before showing anything new", () => {
    const html = line(false);
    expect(html).toContain("2 toggles use the number pad. No number pad? Move them to other keys.");
    expect(html).toContain("Move keys");
    expect(html).toContain("Keep them");
    expect(html).not.toContain("Use new keys");
    expect(line(false, moves.slice(0, 2))).toContain("1 toggle uses the number pad. No number pad? Move it to another key.");
  });

  it("shows old beside new, and applies only from the preview", () => {
    expect(line(true)).toContain("Use new keys");
    const both = renderToStaticMarkup(createElement(NumpadKeys, { move: moves[0]! }));
    expect(both.indexOf("Num 1")).toBeGreaterThan(-1);
    expect(both.indexOf("Ctrl+F8")).toBeGreaterThan(both.indexOf("Num 1"));
    expect(renderToStaticMarkup(createElement(NumpadKeys, { move: moves[2]! }))).toContain("No free key");
  });

  it("has nothing to apply when no key is free", () => {
    const html = line(true, [moves[2]!]);
    expect(html).toContain("No other key is free");
    expect(html).not.toContain("Use new keys");
  });
});
