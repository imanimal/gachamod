import { describe, expect, it } from "vitest";
import { CHECKS } from "./checks";

describe("the release checklist", () => {
  it("keeps every result: ids are unique, and every check says what to do", () => {
    const ids = CHECKS.map((c) => c.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const c of CHECKS) {
      expect(c.id).toMatch(/^[a-z0-9-]+$/);
      expect(c.area.length).toBeGreaterThan(2);
      expect(c.text.length).toBeGreaterThan(20);
      expect(c.text).not.toMatch(/\u2014/);
    }
  });
});
