// A game started elsewhere is said once: by the line under the run button where one shows, else by a message.
import { beforeEach, expect, it, vi } from "vitest";

const at = vi.hoisted(() => ({ said: [] as string[], folded: false, view: "library", game: "zzz", without: "outside" as string | null, menu: false, more: null as null | (() => void), went: null as unknown }));
vi.mock("../../ui/toast", () => ({ toast: (text: string, _bad: unknown, _act: unknown, more?: { run: () => void }) => { at.more = more?.run ?? null; return at.said.push(text); }, dismissToast: () => {} }));
vi.mock("./PlayButton", () => ({ play: () => {}, restartWithMods: () => {} }));
vi.mock("../library/problemsPlace", () => ({ problemsRoute: () => "problems" }));
vi.mock("../../lib/tauri", () => ({ isMenuWindow: () => at.menu }));
vi.mock("../../lib/kickFix", () => ({ openKickGuide: () => {} }));
vi.mock("../../shell/state", () => ({ sideCollapsed: () => at.folded }));
vi.mock("../../lib/running", () => ({ runningNow: () => ({ without: at.without }) }));
vi.mock("../../lib/store", () => ({ allGames: () => [], currentGame: () => ({ id: at.game }), currentRoute: () => ({ view: at.view }), goIn: (...to: unknown[]) => { at.went = to; } }));

const { sayGameNews } = await import("./gameNews");
const said = (now: Partial<typeof at>, about: "without" | "closed" = "without") => {
  Object.assign(at, { said: [], folded: false, view: "library", game: "zzz", without: "outside", menu: false }, now);
  sayGameNews("ZZZ runs without your mods, because it wasn't started here", { game: "zzz", about });
  return at.said.length;
};
beforeEach(() => { at.said = []; });

it("stays silent while the sidebar or Home shows the line", () => {
  expect([said({}), said({ view: "home" }), said({ folded: true, view: "home" })]).toEqual([0, 0, 0]);
});
it("says it where no line shows: a folded sidebar, or another game on screen", () => {
  expect([said({ folded: true }), said({ game: "gi" }), said({ game: "gi", view: "home" })]).toEqual([1, 1, 1]);
});
it("still says why a start from here has no mods, and that a game closed", () => {
  expect([said({ without: "loader" }), said({}, "closed")]).toEqual([1, 1]);
});
it("says it in the menu over the game, which has no such line", () => {
  expect(said({ menu: true })).toBe(1);
});
it("shows the problems of the game it is about, whichever is open by then", () => {
  said({ game: "gi" }, "closed");
  at.more!();
  expect(at.went).toEqual(["zzz", "problems"]);
});
