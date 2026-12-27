import { describe, expect, it } from "vitest";
import { MENU_BINDS } from "./api";
import { padKindOf, padOfBinding, padOfLabel, padWords, type PadButton } from "./pad";
import { ART, DIAGRAMS } from "../ui/padDiagrams";
import { glyphOf, glyphsOf } from "../ui/padGlyphs";
import { PAD_TOKEN, bindingLabel } from "../screens/modtools/keyNames";

describe("whose names a controller's buttons have", () => {
  it("Sony's by its maker's number or name, any other Xbox's", () => {
    for (const id of ["DualSense Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 0ce6)", "Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 09cc)", "054c-0ce6-DualSense Wireless Controller", "DualShock 4", "Wireless Controller"])
      expect(padKindOf(id), id).toBe("ps");
    for (const id of ["Xbox 360 Controller (XInput STANDARD GAMEPAD)", "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)", "Pro Controller (STANDARD GAMEPAD Vendor: 057e Product: 2009)", "8BitDo Ultimate Wireless Controller", ""])
      expect(padKindOf(id), id).toBe("xbox");
  });
});

describe("buttons out of a binding or a readable key", () => {
  it("reads every button both ways", () => {
    for (const token of Object.values(PAD_TOKEN)) {
      const buttons = padOfBinding(token);
      expect(buttons, token).toHaveLength(1);
      expect(padOfLabel(bindingLabel(token)), token).toEqual(buttons);
    }
  });
  it("combinations, as gachamod and as a mod's page writes them", () => {
    expect(padOfBinding(MENU_BINDS.open![0]!)).toEqual(["l3", "r3"]);
    expect(padOfLabel("Pad LB+Pad A")).toEqual(["lb", "a"]);
    expect(padOfLabel("Pad LB+RB+A")).toEqual(["lb", "rb", "a"]);
    expect(padOfLabel("Pad D-pad Up")).toEqual(["up"]);
  });
  it("leaves keyboard keys, a second controller's and unknown ones in words", () => {
    for (const label of ["F6", "Ctrl+H", "A", "", "Pad 2 RB", "Pad Turbo"]) expect(padOfLabel(label), label).toBeNull();
    for (const binding of ["VK_UP", "ctrl VK_F6", "XB2_A", ""]) expect(padOfBinding(binding), binding).toBeNull();
  });
});

describe("the drawing of a controller", () => {
  it("knows where every button is that a key can be, and a way out from it to one side", () => {
    for (const kind of ["xbox", "ps"] as const) {
      const { size: [w, h], lit, leads, link } = DIAGRAMS[kind];
      expect(ART[kind]).toBeTruthy();
      for (const token of Object.values(PAD_TOKEN)) {
        const b = padOfBinding(token)![0]! as keyof typeof lit;
        if (token === "XB_GUIDE") { expect(lit[b]).toBeUndefined(); continue; }
        expect(lit[b], `${kind} ${b}`).toMatch(/^M[\d.]+ [\d.]+c/);
        expect(leads[b].length, `${kind} ${b}`).toBeGreaterThan(1);
        for (const [x, y] of leads[b]) expect(x > 0 && x < w && y > 0 && y < h, `${kind} ${b} ${x},${y}`).toBe(true);
      }
      expect(link.length).toBeGreaterThan(1);
    }
  });
});

describe("the buttons in words and pictures", () => {
  it("in each maker's words", () => {
    expect(padWords([["view", "x"]], "xbox")).toBe("View + X");
    expect(padWords([["view", "x"]], "ps")).toBe("Create + Square");
    expect(padWords([["lb"], ["rb"]], "ps")).toBe("L1, R1");
    expect(padWords([["l3", "r3"]], "xbox")).toBe("Both sticks pressed in");
  });
  it("has a picture of each, and one for both sticks", () => {
    const all: PadButton[] = ["a", "b", "x", "y", "lb", "rb", "lt", "rt", "ls", "rs", "l3", "r3", "view", "menu", "guide", "dpad", "up", "down", "left", "right"];
    for (const kind of ["xbox", "ps"] as const) for (const b of all) {
      const { shapes } = glyphOf(b, kind);
      expect(shapes.length, `${kind} ${b}`).toBeGreaterThan(0);
      expect(JSON.stringify(shapes)).not.toMatch(/NaN|undefined|null/);
    }
    expect(glyphsOf(["r3", "l3"], "xbox")).toHaveLength(1);
    expect(glyphsOf(["lb", "a"], "xbox")).toHaveLength(2);
  });
});
