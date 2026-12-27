// What "Set up" on the first start does, in one go: which games show, XXMI Launcher and the mod loaders they lack, then the
// mods and presets other managers have here (lib/bringIn.ts). It lives outside the page, so it goes on after "Skip". What
// is done already is skipped, so "Try again" carries on where it stopped. Owner: SETTINGS/AI area.
import { useSyncExternalStore } from "react";
import { errorText, games as gamesApi, library, type GameId, type GameState } from "../../lib/api";
import { bringInAll, findAll, keyOf, offerDownloads, recordBringIn, resultText, type Found } from "../../lib/bringIn";
import type { Entry } from "../../lib/history";
import { notesText } from "../../lib/notes";
import { gameName } from "../../lib/games";
import { canInstallLoader, hasMods, installLoaders, lookedText, setupError } from "../../lib/setup";
import { allGames, emitApp, setGames } from "../../lib/store";
import { toast } from "../../ui/toast";
import { installLatest } from "../browse/actions";
import { setOn } from "../library/actions";
import { t, tn } from "../../lib/i18n";
import { firstPage, markOnboarded } from "./state";

export interface Brought {
  /** "Brought in 12 mods and made 3 profiles." */
  text: string;
  /** Takes the copies and profiles back out. Null when there are none: then only settings came besides what moved. */
  undo: Entry | null;
  /** Managers whose mods moved into Mods, which stay there. */
  moved: string[];
  /** Managers that were open, so nothing came from them. */
  open: string[];
  problems: string | null;
}
export interface Run {
  state: "idle" | "loader" | "mods" | "done";
  /** The manager and game coming in now ("JASM for Genshin"), and how many are done. */
  what: string | null;
  at: number;
  of: number;
  error: string | null;
  brought: Brought | null;
  /** Mods of other managers that turned up only once the games had their folders. */
  late: Found[];
  /** Mods of other managers come in with this one. */
  brings: boolean;
  /** Mods picked meanwhile, by GameBanana's number: one of those coming in can be the same, so these go in after. */
  next: Array<{ game: GameId; mod: number }>;
}
const IDLE: Run = { state: "idle", what: null, at: 0, of: 0, error: null, brought: null, late: [], brings: false, next: [] };
let run: Run = IDLE;
const subs = new Set<() => void>();
const put = (p: Partial<Run>) => { run = { ...run, ...p }; subs.forEach((f) => f()); };
export const useRun = () => useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => run);
export const resetRun = () => { if (run.state === "idle" || run.state === "done") put(IDLE); };

const byId = (ids: GameId[]) => ids.map((id) => allGames().find((g) => g.id === id)).filter((g): g is GameState => !!g);

/** The found games in `ids` show in the sidebar, the ones left out don't. */
async function showGames(ids: GameId[], out: GameId[]) {
  for (const g of byId([...ids, ...out])) {
    const want = ids.includes(g.id);
    if (g.shown !== want) setGames(await gamesApi.setShown(g.id, want));
  }
}

async function bringIn(found: Found[], args = false) {
  put({ state: "mods", at: 0, of: found.length, what: null });
  let at = -1;
  const r = await bringInAll(found, (what) => put({ what, at: ++at }), args);
  for (const g of r.games) emitApp({ type: "library-refresh", game: g });
  const undo = recordBringIn(r, found, args);
  put({ brought: {
    text: resultText(r) ?? (r.problems.length || r.open.length ? t("Nothing came in.") : t("Everything was already here.")),
    undo: r.back ? undo : null, moved: r.moved, open: r.open, problems: r.problems.length ? notesText(r.problems) : null,
  } });
  offerDownloads(r.downloads);
}

/** Install one of the mods the page offers, at once or after the ones that come in. One that came in with those goes on. */
export function pickMod(game: GameId, mod: number) {
  if (run.brings && (run.state === "loader" || run.state === "mods")) put({ next: [...run.next, { game, mod }] });
  else void installLatest(game, mod, undefined, false, false);
}
async function installNext() {
  const { next } = run;
  if (!next.length) return;
  for (const { game, mod } of next) {
    const all = await library.list(game).catch(() => []), same = all.filter((m) => m.source?.modId === mod);
    if (!same.length) await installLatest(game, mod, undefined, false, false);
    else if (!same.some((m) => m.enabled)) await setOn(game, [same[0]!], true, all);
  }
  put({ next: [] });
}

let last: Parameters<typeof setUp> | null = null;
/** Set up `ids` and leave `out` out of the sidebar. `found`: what to bring in, null when that was unticked. `args`: with the launch
 *  arguments the other managers start the games with. `seen`: what the page showed, picked or not. */
export async function setUp(ids: GameId[], out: GameId[], found: Found[] | null, args = false, seen: Found[] = []) {
  if (run.state === "loader" || run.state === "mods") return;
  last = [ids, out, found, args, seen];
  put({ ...IDLE, state: "loader", brings: !!found?.length });
  try {
    await showGames(ids, out);
    const need = byId(ids).filter(canInstallLoader);
    if (need.length && !await installLoaders(need.map((g) => g.id), true)) { fail(setupError() ?? lookedText({ installing: true })); return; }
    if (found?.length) await bringIn(found, args);
    // a manager whose mods sit where the game's loader is now: say so before anything is copied
    if (found && need.length) put({ late: (await findAll(byId(ids)).catch(() => [])).filter((f) => !seen.some((s) => keyOf(s) === keyOf(f))) });
    put({ state: "done", what: null });
    void installNext();
    if (firstPage()) { markOnboarded(); return; }
    // skipped meanwhile: say it where they are now
    const ready = byId(ids).filter(hasMods);
    if (ready.length) toast(ready.length === 1 ? t("{game} is ready", { game: gameName(ready[0]) }) : tn(ready.length, "{n} game is ready", "{n} games are ready"));
  } catch (e) { fail(errorText(e)); }
}

/** It stopped: the page says why with "Try again" on its button, and after a skip a toast does. */
function fail(error: string) {
  put({ state: "idle", error });
  void installNext();
  if (firstPage() || !last) return;
  const again = last;
  toast(t("Couldn't finish setting up: {error}", { error }), true, { label: t("Try again"), run: () => void setUp(...again) });
}

/** Bring in what turned up late. */
export async function bringLate() {
  const found = run.late;
  put({ late: [] });
  try { await bringIn(found); } catch (e) { toast(errorText(e), true); }
  put({ state: "done", what: null });
}
