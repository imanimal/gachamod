import { describe, expect, it } from "vitest";
import { call, onCallDone, registerDemo, type CallDone } from "./tauri";

describe("onCallDone", () => {
  it("never hands on a pasted API key", async () => {
    const heard: CallDone[] = [];
    const got: unknown[] = [];
    registerDemo({ ai_key_set: (a) => { got.push(a); }, settings_get: () => "1" });
    const off = onCallDone((c) => heard.push(c));
    await call("ai_key_set", { provider: "gemini", key: "AIza-pasted" });
    await call("settings_get", { key: "ui.lang" });
    await new Promise((res) => setTimeout(res, 0));
    off();
    expect(got).toEqual([{ provider: "gemini", key: "AIza-pasted" }]);
    expect(heard.map((c) => c.args)).toEqual([{ provider: "gemini", key: "(hidden)" }, { key: "ui.lang" }]);
  });
});
