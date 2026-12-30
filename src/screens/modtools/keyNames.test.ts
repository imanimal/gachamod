import { describe, expect, it } from "vitest";
import { tokenLabel, tokenOf } from "./keyNames";

describe("keys on a German keyboard", () => {
  it("go by the Windows key code, not by where the key sits", () => {
    // ß stands where a US keyboard has "-", Z where it has Y
    expect(tokenOf({ code: "Minus", key: "ß", keyCode: 219 })).toBe("VK_OEM_4");
    expect(tokenOf({ code: "KeyY", key: "z", keyCode: 90 })).toBe("Z");
    expect(tokenLabel("VK_OEM_4")).toBe("ß");
  });

  it("leaves the number pad and the other keys as they were", () => {
    expect(tokenOf({ code: "Numpad1", key: "1", keyCode: 97 })).toBe("VK_NUMPAD1");
    expect(tokenOf({ code: "Digit5", key: "5", keyCode: 53 })).toBe("5");
    expect(tokenOf({ code: "KeyJ", key: "j" })).toBe("J");
  });
});
