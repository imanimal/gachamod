import { expect, it } from "vitest";
import type { Problem } from "../../lib/api";
import { fileFix } from "./fixKinds";

it("changes a key the loader can't read in one press, and asks for one when it can't tell which was meant", () => {
  const bad = (to: string | null) => ({ kind: "bad_key", fix: { kind: "key", ini: "merged.ini", from: "_", to, inis: ["KeySwapBracelet"] } }) as unknown as Problem;
  expect(fileFix(bad("VK_OEM_MINUS"))).toBe("fix");
  expect(fileFix(bad(null))).toBe("choose");
});
