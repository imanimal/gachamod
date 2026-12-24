// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import { describe, expect, it } from "vitest";

const fs = nodeFs as unknown as {
  readdirSync(dir: URL): string[];
  readFileSync(file: URL, encoding: "utf8"): string;
};

/* A player can pick any accent colour, black and white included. A part filled with the accent must take its text
   colour from the theme's token for text on the accent (--on-accent, which lib/theme.ts sets to light text on a dark
   pick), never a fixed colour: New Eridu's picked segment showed black text on a black fill. */

const DIR = new URL("../styles/themes/", import.meta.url);
/** Fills that follow the picked colour. Fixed colours (New Eridu's yellow) and light mixes (Solaris' --gold-hi) don't. */
const PICKED_FILL = /var\(--(acc|acc-lo|acc-hi|accent|gold|sig|type|accent-pick)\)/;
/** Themes with a colour picker (THEMES[].accents in lib/theme-info.ts). */
const PICKABLE = /^(zzz|gi|ww|ef|pp|hi3|dot)[-.]/;
const FIXED_COLOR = /(?:^|[;\s])color\s*:\s*(#[0-9a-f]{3,8}|black|white|rgb\([^)]*\))/i;

function offenders(file: string): string[] {
  const text = fs.readFileSync(new URL(file, DIR), "utf8").replace(/\/\*[\s\S]*?\*\//g, (c) => c.replace(/[^\n]/g, " "));
  const out: string[] = [];
  for (const m of text.matchAll(/([^{};]+)\{([^{}]*)\}/g)) {
    const bg = /background(?:-color)?\s*:([^;]*)/.exec(m[2]!);
    const color = FIXED_COLOR.exec(m[2]!);
    // an empty ::before or ::after draws a line or a shape, with no text to read
    const drawing = /::(before|after)\s*$/.test(m[1]!) && /content\s*:\s*""/.test(m[2]!);
    if (bg && PICKED_FILL.test(bg[1]!) && color && !drawing) {
      const line = text.slice(0, m.index! + m[1]!.length).split("\n").length;
      out.push(`${file}:${line} ${m[1]!.trim()} { color: ${color[1]} }`);
    }
  }
  return out;
}

describe("text on a picked accent", () => {
  it("uses the theme's on-accent colour in every theme", () => {
    const files = fs.readdirSync(DIR).filter((f) => f.endsWith(".css") && PICKABLE.test(f));
    expect(files.flatMap(offenders)).toEqual([]);
  });
});
