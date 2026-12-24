import { describe, expect, it } from "vitest";
import { MODELS, readRuns } from "./ai";

describe("the model choices", () => {
  it("never name a version", () => {
    for (const m of Object.values(MODELS).flat()) expect(`${m.value} ${m.label} ${m.title}`).not.toMatch(/\d/);
  });

  it("follow the newest when the saved pick named a version, and keep a typed name", () => {
    const read = (o: object) => readRuns(JSON.stringify(o));
    expect(read({ "claude-api": { model: "claude-sonnet-9-1", effort: "high" } })["claude-api"]).toEqual({ model: "sonnet", effort: "high" });
    expect(read({ "claude-api": { model: "claude-opus-9-1", effort: "" } })["claude-api"]!.model).toBe("");
    expect(read({ "openai-api": { model: "gpt-9.2-sol", effort: "" } })["openai-api"]!.model).toBe("sol");
    expect(read({ "claude-api": { model: "claude-sonnet-9-1", effort: "", typed: true } })["claude-api"]!.model).toBe("claude-sonnet-9-1");
    expect(read({ "openai-api": { model: "gpt-9-mini", effort: "" } })["openai-api"]!.model).toBe("gpt-9-mini");
  });
});
