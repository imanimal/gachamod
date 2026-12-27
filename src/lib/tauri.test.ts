import { describe, expect, it } from "vitest";
import { call, onCallDone, registerDemo, type CallDone } from "./tauri";

describe("onCallDone", () => {
  it("never hands on a pasted API key or a pairing link", async () => {
    const heard: CallDone[] = [];
    const got: unknown[] = [];
    registerDemo({ ai_key_set: (a) => { got.push(a); }, gb_remote_pair: (a) => { got.push(a); }, settings_get: () => "1" });
    const off = onCallDone((c) => heard.push(c));
    await call("ai_key_set", { provider: "gemini", key: "AIza-pasted" });
    await call("gb_remote_pair", { url: "gachamod://rdl/1234567/s3cret" });
    await call("settings_get", { key: "ui.lang" });
    await new Promise((res) => setTimeout(res, 0));
    off();
    expect(got).toEqual([{ provider: "gemini", key: "AIza-pasted" }, { url: "gachamod://rdl/1234567/s3cret" }]);
    expect(heard.map((c) => c.args)).toEqual([{ provider: "gemini", key: "(hidden)" }, { url: "(hidden)" }, { key: "ui.lang" }]);
  });
});
