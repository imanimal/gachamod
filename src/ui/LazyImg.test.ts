// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import { expect, it } from "vitest";
import { SKIPPED_CARDS } from "./LazyImg";

const fs = nodeFs as unknown as { readdirSync(dir: string, opts: { recursive: true }): string[]; readFileSync(file: string, encoding: "utf8"): string };

// LazyImg names the cards whose insides the browser skips off screen, since asking for each picture is slow
it("knows every card with content-visibility: auto", () => {
  const css = fs.readdirSync("src", { recursive: true }).filter((f) => f.endsWith(".css")).map((f) => fs.readFileSync(`src/${f}`, "utf8")).join("\n")
    .replace(/\/\*[\s\S]*?\*\//g, "");
  const cards = [...css.matchAll(/([^{}]+)\{[^{}]*content-visibility:\s*auto/g)].map((m) => m[1]!.trim());
  expect(cards.sort()).toEqual(SKIPPED_CARDS.split(", ").map((s) => s.replace(":not(.is-row)", "")).sort());
});
