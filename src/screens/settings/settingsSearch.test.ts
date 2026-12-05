// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import { describe, expect, it } from "vitest";

const fs = nodeFs as unknown as {
  readdirSync(dir: URL, opts: { recursive: true; encoding: "utf8" }): string[];
  readFileSync(file: URL, encoding: "utf8"): string;
};

// Reads the source rather than importing settingsSearch.ts, which pulls in the app's store and API.
const SRC = new URL("../../", import.meta.url);
const tsx = fs.readdirSync(SRC, { recursive: true, encoding: "utf8" })
  .map((f) => f.replaceAll("\\", "/"))
  .filter((f) => f.endsWith(".tsx"));
const markup = tsx.map((f) => fs.readFileSync(new URL(f, SRC), "utf8")).join("\n");
const search = fs.readFileSync(new URL("./settingsSearch.ts", import.meta.url), "utf8");

describe("settings search", () => {
  it("lists every setting row", () => {
    const rows = new Set([...markup.matchAll(/\bid="(set-[a-z0-9-]+)"/g)].map((m) => m[1]));
    const listed = new Set([...search.matchAll(/^\s*\["(set-[a-z0-9-]+)"/gm)].map((m) => m[1]));
    expect([...rows].filter((id) => !listed.has(id)).sort()).toEqual([]);
  });

  // Settings.tsx draws each page's panels, with its "Advanced settings" row as {more("page")} before the panels for
  // tinkerers; settingsSearch.ts marks those panels `more`, which the search and the routes go by. The two must agree.
  it("marks the same panels advanced as Settings draws under Advanced settings", () => {
    const screen = fs.readFileSync(new URL("./Settings.tsx", import.meta.url), "utf8");
    const registered = screen.slice(screen.indexOf("registerPanels({"), screen.indexOf("});", screen.indexOf("registerPanels({")));
    const component = new Map([...registered.matchAll(/(?:"([a-z-]+)"|([a-z]+)): ([A-Z][A-Za-z]+)/g)].map((m) => [m[1] ?? m[2]!, m[3]!]));
    const drawn = screen.slice(screen.indexOf("{{", screen.indexOf("<Paged")), screen.indexOf("}}", screen.indexOf("<Paged")));
    const pageMarkup = new Map([...drawn.matchAll(/^\s*"?([a-z-]+)"?: (<.*>),$/gm)].map((m) => [m[1]!, m[2]!]));
    /** The panels a page draws, before and after its Advanced settings row: its own, or with `copies` those of other
     *  pages too. */
    const parts = (markup: string, copies = false) => markup.split("{more(").map((part) => [...part.matchAll(/<([A-Z][A-Za-z]+)((?: [a-zA-Z]+)*) ?\/>/g)]
      .filter((m) => copies || !m[2]!.split(" ").includes("copy")).map((m) => m[1]!));
    const sections = [...search.slice(search.indexOf("export const SECTIONS"), search.indexOf("export const SETTINGS"))
      .matchAll(/^\s*\{ id: "([^"]+)", page: "([^"]+)",.*?( more: true)? \},$/gm)].map((m) => ({ id: m[1]!, page: m[2]!, more: !!m[3] }));
    expect(sections.length).toBeGreaterThan(40);
    const wrong = sections.filter((s) => {
      const markup = pageMarkup.get(s.page);
      const name = component.get(s.id);
      if (!markup || !name) return true;
      const [basic = [], advanced = []] = parts(markup);
      return s.more ? !advanced.includes(name) : !basic.includes(name);
    }).map((s) => s.id);
    expect(wrong).toEqual([]);
    // a page with an Advanced settings row names itself in it, and draws something after it
    for (const [page, markup] of pageMarkup) {
      for (const m of markup.matchAll(/\{more\("([a-z-]+)"/g)) expect([page, m[1]]).toEqual([page, page]);
      if (markup.includes("{more(")) expect([page, parts(markup, true)[1]?.length ?? 0]).not.toEqual([page, 0]);
    }
  });
});
