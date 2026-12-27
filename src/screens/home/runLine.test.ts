// The quiet place under the run button: what it says of a running game, and when.
import { beforeAll, describe, expect, it, vi } from "vitest";
import type { GameNow, GameState } from "../../lib/api";

vi.stubGlobal("window", Object.assign(new EventTarget(), { location: { search: "", hash: "", pathname: "/" }, matchMedia: () => ({ matches: false, addEventListener() {} }) }));
const { createElement } = await import("react");
const { renderToStaticMarkup } = await import("react-dom/server");
let RunLine: typeof import("./RunLine")["RunLine"];
beforeAll(async () => { ({ RunLine } = await import("./RunLine")); }, 60_000);

const line = (now: Partial<GameNow>) => renderToStaticMarkup(createElement(RunLine, { running: true, note: null, game: { id: "zzz", name: "Zenless Zone Zero", running: true, enabledCount: 1,
  now: { without: null, modsIn: false, menu: "F7", menuKnown: false, menuBlocked: false, admin: false, ...now } } as GameState })).replace(/<[^>]+>/g, "|").replace(/\|+/g, "|");

describe("a running game", () => {
  it("names the menu's key once the mods are in it, not before", () => {
    expect(line({})).toBe("");
    expect(line({ menuBlocked: true, admin: true })).toBe("");
    expect(line({ modsIn: true })).toBe("|F7 in the game: change skins|");
    expect(line({ modsIn: true, menuKnown: true })).toBe("");
    expect(line({ modsIn: true, menuBlocked: true, admin: true })).toContain("Restart as administrator");
  });
  it("without its mods says only that", () => {
    expect(line({ without: "outside" })).toBe("|Running without mods|Restart with mods|");
  });
});
