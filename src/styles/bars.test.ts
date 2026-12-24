// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import { expect, it } from "vitest";

const fs = nodeFs as unknown as {
  readdirSync(dir: URL, opts: { recursive: true; encoding: "utf8" }): string[];
  readFileSync(file: URL, encoding: "utf8"): string;
};

// The app draws its own scrollbars (base.css). In Chromium, scrollbar-color or any scrollbar-width but none switches
// that off for the box it's on, and Windows' bar shows there: a full-height track with an arrow at each end (the
// characters in Mods had it, from one `scrollbar-width: thin`). Themes give colours only.
it("no stylesheet brings Windows' own scrollbars back", () => {
  const SRC = new URL("../", import.meta.url);
  const bad: string[] = [];
  for (const f of fs.readdirSync(SRC, { recursive: true, encoding: "utf8" })) {
    if (!/\.(css|tsx?|js)$/.test(f) || /bars\.test\.ts$/.test(f)) continue;
    const text = fs.readFileSync(new URL(f.replaceAll("\\", "/"), SRC), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    for (const m of text.matchAll(/scrollbar-?color\s*:[^;}]*|scrollbar-?width\s*:(?![\s"']*(?:none|auto))[^;}]*/gi)) bad.push(`${f}: ${m[0]}`);
    if (/styles[\\/]themes/.test(f) && text.includes("::-webkit-scrollbar")) bad.push(`${f}: its own scrollbar, set --scroll instead`);
  }
  expect(bad).toEqual([]);
});
