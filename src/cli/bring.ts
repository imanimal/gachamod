// The command line's move from other mod managers: what Settings, Mods from other managers does. Owner: MODTOOLS area.
import { migrate } from "../lib/api";
import { bringInAll, findAll, recordBringIn, resultText, type Found } from "../lib/bringIn";
import { settingsText } from "../lib/bringSettings";
import { english } from "../lib/i18n";
import { allGames, emitApp } from "../lib/store";
import { No, inTurn, lines, plural, size, type Answer, type Ctx } from "./answer";
import { gameNamed, gameOf } from "./games";
import { fits } from "./match";
import { YES, need } from "./risks";

const name = (f: Found) => english(f.name);
const game = (id: string) => allGames().find((g) => g.id === id)?.name ?? id;
const brings = (f: Found) => [f.mods > 0 && plural(f.mods, "mod"), f.presets > 0 && plural(f.presets, "preset"), f.details > 0 && `details for ${plural(f.details, "mod")}`, !!f.settings?.length && plural(f.settings.length, "setting")].filter(Boolean).join(", ") || "nothing new";
const data = (f: Found) => ({ manager: f.id, name: name(f), game: f.game, mods: f.mods, presets: f.presets, details: f.details, settings: f.settings ?? [], launchArguments: f.args ?? null, copyBytes: f.bytes, moves: f.kind !== "other", open: f.running });

/** In every game that is set up, or the one named with --game. */
async function found(c: Ctx): Promise<Found[]> {
  const asked = c.opt("game");
  // reads the games when nothing has yet
  if (!allGames().length) await gameOf(c).catch(() => {});
  c.note("Looking for other mod managers");
  return findAll(asked ? [await gameNamed(asked)] : allGames().filter((g) => g.shown));
}
const row = (f: Found) => `  ${f.id}  ${name(f)}, ${game(f.game)}: ${brings(f)}${f.bytes ? `, copies take ${size(f.bytes)}` : ""}${f.kind !== "other" ? ". Moves the mods" : ""}${f.running ? ". Open right now, so close it first" : ""}${f.settings?.length ? `\n    ${english(settingsText(f.settings))}` : ""}${f.args ? `\n    Starts the game with ${f.args}. That stays out without --launch-arguments` : ""}`;

export async function list(c: Ctx): Promise<Answer> {
  const l = await found(c);
  return { text: l.length ? lines("Other mod managers with something to bring over:", ...l.map(row), "gachamod-cli import bring <manager>, or import bring --all") : "No other mod manager on this PC has anything new for gachamod", data: { found: l.map(data) } };
}

export const bring = (c: Ctx): Promise<Answer> => inTurn(async () => {
  const l = await found(c), asked = c.args[0];
  // one manager can have mods for several games: its name means all of them
  const mine = c.has("all") ? l : fits(l, asked!, (f) => ({ id: f.id, name: name(f) }));
  if (!mine.length) throw new No(asked ? `No "${asked}" with anything to bring over. gachamod-cli import lists what there is` : "No other mod manager on this PC has anything new for gachamod", "not_found");
  if (!c.has("all") && new Set(mine.map((f) => f.id)).size > 1) throw new No(lines(`"${asked}" fits several managers, so nothing was done:`, ...mine.map(row)), "several", { fits: mine.map(data) });
  const moves = mine.filter((f) => f.kind !== "other");
  if (moves.length) need(c.has, { flag: YES, text: lines("This moves mods out of the other manager's folder into Mods, and Undo can't move them back:", ...moves.map(row)) }, { wouldMove: moves.map(data) });
  const args = c.has("launch-arguments");
  const r = await bringInAll(mine, (what) => c.note(`Bringing in ${english(what)}`), args);
  recordBringIn(r, mine, args);
  for (const g of r.games) emitApp({ type: "library-refresh", game: g });
  let queued = 0;
  if (r.downloads.length && c.has("download-missing")) queued = (await migrate.download(r.downloads)).queued;
  const text = lines(
    english(resultText(r) ?? "Nothing new came in"),
    r.open.length > 0 && `Still open, so left alone: ${r.open.map((x) => english(x)).join(", ")}`,
    r.downloads.length > 0 && (queued ? `Downloading ${plural(queued, "mod")} the presets name` : `${plural(r.downloads.length, "mod")} in the presets aren't on this PC. GameBanana has them: --download-missing gets them`),
    ...r.problems.map((p) => english(p)),
  );
  const out = { mods: r.mods, profiles: r.profiles, details: r.details, settings: r.settings ?? [], games: r.games, open: r.open, missing: r.downloads.length, downloading: queued, problems: r.problems };
  if (!r.mods && !r.profiles && !r.details && !r.settings?.length && (r.problems.length || r.open.length)) throw new No(text, "failed", out);
  return { text, data: out };
});
