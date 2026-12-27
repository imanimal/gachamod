// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import { expect, it } from "vitest";

const fs = nodeFs as unknown as { readdirSync(dir: URL): string[]; readFileSync(file: URL, encoding: "utf8"): string };

// A window has one filled button: whatever stands beside it in its foot is words or an outline, in every theme
// (Genshin and WuWa once filled "Don't install" like "Install").
it("no theme fills a ghost or secondary button in a window's foot", () => {
  const dir = new URL("./themes/", import.meta.url), bad: string[] = [];
  for (const f of fs.readdirSync(dir).filter((x) => x.endsWith(".css"))) {
    const css = fs.readFileSync(new URL(f, dir), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    for (const [, sel = "", body = ""] of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
      if (!/\.dialog-f\b/.test(sel) || !/\.btn-(ghost|secondary)/.test(sel) || /:hover|:not\(\.btn-ghost/.test(sel)) continue;
      // --field is the paper's own colour (Petit Planet)
      if (/background(-color)?:(?!\s*(none|transparent|var\(--field\)))/.test(body)) bad.push(`${f}: ${sel.trim()}`);
    }
  }
  expect(bad).toEqual([]);
});
