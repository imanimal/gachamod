import { describe, expect, it } from "vitest";
import { hexOf, knownIn, rgbOf, valueOf, written, type SetRow } from "./known";

const ini = (values: Record<string, string>, file = "SilverPalaceDualSense.ini") => ({ file, values: Object.entries(values).map(([key, value]) => ({ section: "DualSense", key, value })) });
const MAIN = { LeftDeadzone: "0.14", RightDeadzone: "0.14", TriggerThreshold: "0.12", RumbleStrength: "1.0", TouchpadAsSpecialLeft: "1", CreateAsSpecialLeft: "0", LightbarR: "110", LightbarG: "175", LightbarB: "255",
  TriggerMode: "1", TriggerStrength: "35", PreloadPS5Icons: "1", RefreshPulseMode: "1", ChainLoadDLL: "", EnableLog: "1" };
const keys = (rows: SetRow[]) => rows.flatMap((r) => (r.kind === "colour" ? r.keys : [r.key]));

describe("known settings", () => {
  it("shows what the readme explains, never the key that loads another program", () => {
    const [one] = knownIn([ini(MAIN)]);
    expect(keys(one!.rows)).toEqual(["TriggerMode", "TriggerStrength", "RumbleStrength", "LightbarR", "LightbarG", "LightbarB", "LeftDeadzone", "RightDeadzone", "TouchpadAsSpecialLeft", "CreateAsSpecialLeft", "PreloadPS5Icons"]);
  });
  it("shows each edition's own setting", () => {
    const [one] = knownIn([ini({ ...MAIN, ForcePS5Icons: "1" })]);
    expect(keys(one!.rows)).toContain("ForcePS5Icons");
    expect(keys(one!.rows)).not.toContain("PreloadPS5Icons");
  });
  it("leaves out rows the file has no keys for, and files nobody described", () => {
    expect(keys(knownIn([ini({ LightbarR: "1", LightbarG: "2", RumbleStrength: "1.0" })])[0]!.rows)).toEqual(["RumbleStrength"]);
    expect(knownIn([ini(MAIN, "camera.ini"), ini({}, "SilverPalaceDualSense.ini")])).toEqual([]);
    expect(knownIn([ini(MAIN, "sub/silverpalacedualsense.INI")])).toHaveLength(1);
  });
  it("reads and writes values the way the file has them", () => {
    expect(valueOf(ini(MAIN), "dualsense", "triggermode")).toBe("1");
    expect(hexOf(["110", "175", "255"])).toBe("#6eafff");
    expect(rgbOf("#6eafff")).toEqual(["110", "175", "255"]);
    expect(hexOf(["300", "-4", undefined])).toBe("#ff0000");
    const rows = knownIn([ini(MAIN)])[0]!.rows, slider = (key: string) => rows.find((r) => r.kind === "slider" && r.key === key) as Extract<SetRow, { kind: "slider" }>;
    expect([written(slider("RumbleStrength"), 1.1 + 0.1), written(slider("LeftDeadzone"), 0.7), written(slider("TriggerStrength"), 40)]).toEqual(["1.2", "0.40", "40"]);
  });
});
