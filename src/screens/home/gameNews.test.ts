// A game started elsewhere is said once: by the line under the run button where one shows, else by a message.
import { beforeEach, expect, it, vi } from "vitest";

const at = vi.hoisted(() => ({ said: [] as string[], folded: false, view: "library", game: "zzz", without: "outside" as string | null }));
vi.mock("../../ui/toast", () => ({ toast: (text: string) => at.said.push(text), dismissToast: () => {} }));
vi.mock("./PlayButton", () => ({ play: () => {}, restartWithMods: () => {} }));
vi.mock("../library/problemsPlace", () => ({ openProblems: () => {} }));
vi.mock("../../lib/kickFix", () => ({ openKickGuide: () => {} }));
vi.mock("../../shell/state", () => ({ sideCollapsed: () => at.folded }));
vi.mock("../../lib/running", () => ({ runningNow: () => ({ without: at.without }) }));
vi.mock("../../lib/store", () => ({ allGames: () => [], currentGame: () => ({ id: at.game }), currentRoute: () => ({ view: at.view }) }));

const { sayGameNews } = await import("./gameNews");
const said = (now: Partial<typeof at>, about: "without" | "closed" = "without") => {
  Object.assign(at, { said: [], folded: false, view: "library", game: "zzz", without: "outside" }, now);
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
