import { describe, expect, it } from "vitest";
import { banLine } from "./banReports";

const line = (name: string, gbId: number | null = null, program = true) => banLine({ gbId, name, program });

describe("the line about bans", () => {
  it("is there for a report, and for what the server counts", () => {
    expect(line("Native PS5/4 Controller", 756981)).toMatch(/^A player reported/);
    expect(line("NTECarTaxi - Better Driving & Taxi", 752157)).toMatch(/server counts/);
    for (const n of ["Infinite Stamina", "One Hit Kill", "AutoFarm v2", "Damage x10", "Auto Pick Up", "无限体力"]) expect(line(n), n).not.toBe(null);
  });
  // every other mod with a program on GameBanana on 2026-12-25
  it("isn't for looks and comfort", () => {
    for (const n of ["Sprint Without Dodge", "Custom Weather Odds - Snow in Random Weather", "PC Time Sync", "Minute Clock", "Stay Close Camera", "Hold to Walk - No Toggle Popup", "No Speed FX", "Reserve Gauges",
      "GearPreset", "NTEDecal - Images on Walls & Roads", "NTECompanion – Your characters follow you", "Changing Hair Color", "Change Eye Color", "Remove NPC vehicles", "Ride Together | 载具同乘", "Censorship Remover",
      "Iron Ogre Tank Free Pitch Angle", "自由相机", "NTEModKit", "Chest Lines - Chest & Puzzle Locator", "Cursor Lock", "Big or small", "镜头解锁 · CameraUnlock", "Streamlined Sprinting and Dodging便利化的冲刺与闪避"]) expect(line(n), n).toBe(null);
    expect(line("Damage Dealer Outfit", null, false)).toBe(null);
  });
});
