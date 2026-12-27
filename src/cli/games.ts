// The command line's games: which one is meant, status, starting one, and loading changes in it. Owner: SYSTEM area.
import { admin, app, appUpdate, dev, library, queue, type GameState } from "../lib/api";
import { needsPakLoader } from "../lib/games";
import { allGames, currentGame, refreshGames, setGame } from "../lib/store";
import { canPlay, hasPaks, play } from "../screens/home/PlayButton";
import { No, errorWords, heard, inTurn, lines, plural, table, type Answer, type Ctx } from "./answer";
import { oneOf } from "./match";

let looked = false;
/** The games, once they're read. On a very first start, when none is ready yet, gachamod looks for them on this PC first. */
async function known(): Promise<GameState[]> {
  try {
    let list = allGames();
    if (!list.length) list = await refreshGames();
    if (!looked && !list.some((g) => g.modsDir)) list = await refreshGames(true);
    looked = true;
    return list;
  } catch (e) { throw new No(`gachamod couldn't read the games: ${errorWords(e)}`); }
}

const row = (g: GameState) => `${g.id.padEnd(4)} ${g.name}`;
export async function gameNamed(asked: string): Promise<GameState> {
  return oneOf(await known(), asked, (g) => ({ id: g.id, name: g.name, more: `${g.short} ${g.importer}` }), { what: "game", show: row, where: "gachamod-cli games lists them." });
}

/** The game a command is about: --game, else the one gachamod is on. */
export async function gameOf(c: Ctx): Promise<GameState> {
  const asked = c.opt("game");
  if (asked) return gameNamed(asked);
  await known();
  const g = currentGame();
  if (!g) throw new No("gachamod isn't on a game yet. Name one with --game", "not_set_up");
  return g;
}
/** The same, with a Mods folder to work in. */
export async function readyGame(c: Ctx): Promise<GameState> {
  const g = await gameOf(c);
  if (!g.modsDir || g.modsMissing) throw new No(g.modsDir ? `${g.name}'s Mods folder isn't there right now (${g.modsDir})` : `${g.name} isn't set up in gachamod yet. Open gachamod and set it up, or pick another game with --game`, "not_set_up");
  return g;
}

const gameData = (g: GameState) => ({ id: g.id, name: g.name, setUp: !!g.modsDir && !g.modsMissing, shown: g.shown, running: g.running, mods: g.modCount, on: g.enabledCount, modsFolder: g.modsDir });

export async function gamesList(): Promise<Answer> {
  await known();
  const list = await refreshGames(), now = currentGame()?.id;
  return {
    text: table(list.map((g) => [g.id === now ? "*" : "", g.id, g.name, g.modsDir ? `${plural(g.modCount, "mod")}, ${g.enabledCount} on` : "not set up", g.running ? "running" : ""])),
    data: { current: now ?? null, games: list.map(gameData) },
  };
}

export async function gamesUse(c: Ctx): Promise<Answer> {
  const g = await gameNamed(c.args[0]!);
  if (!g.shown) throw new No(`${g.name} is hidden in gachamod. Show it in Settings, Games first`, "not_set_up");
  setGame(g.id);
  return { text: `gachamod is on ${g.name} now`, data: gameData(g) };
}

export async function status(): Promise<Answer> {
  await known();
  // nothing read the Mods folder yet on a very first start: "0 mods" would be wrong
  const first = currentGame();
  if (first?.modsDir && !first.modCount) await library.scan(first.id).catch(() => {});
  const [list, info, rights, q, update] = await Promise.all([refreshGames(), app.info(), admin.state().catch(() => null), queue.get(), appUpdate.status().catch(() => null)]);
  const now = currentGame(), ready = list.filter((g) => g.modsDir), choices = q.items.filter((i) => i.state === "needsChoice");
  const going = q.summary.running + q.summary.waiting, next = update?.available ? update.release?.version : null;
  return {
    text: lines(
      `gachamod ${info.version}${rights?.elevated ? ", as administrator" : ""}`,
      now ? `On ${now.name}` : "On no game yet",
      ready.length > 0 && table(ready.map((g) => ["", g.id, g.name, `${plural(g.modCount, "mod")}, ${g.enabledCount} on`, g.running ? "running" : ""])),
      !ready.length && "No game is set up yet. Open gachamod to set one up",
      going > 0 && `${plural(going, "download")} going`,
      choices.length > 0 && `${plural(choices.length, "download")} waiting for a choice: gachamod-cli downloads`,
      q.summary.failed > 0 && `${plural(q.summary.failed, "download")} didn't work: gachamod-cli downloads`,
      next && `gachamod ${next} is out`,
    ),
    data: { version: info.version, admin: !!rights?.elevated, current: now?.id ?? null, games: ready.map(gameData), downloads: { going, waitingForChoice: choices.length, failed: q.summary.failed }, update: next ?? null },
  };
}

export async function playGame(c: Ctx): Promise<Answer> {
  const g = c.args[0] ? await gameNamed(c.args[0]) : await gameOf(c), bare = c.has("without-mods");
  if (!canPlay(g)) throw new No(`gachamod doesn't know where ${g.name} is yet. Set the folders in Settings, Games`, "not_set_up");
  if (g.running) return { text: `${g.name} is running already`, data: { game: g.id, running: true } };
  if (!bare && needsPakLoader(g) && !g.loaderSeen && g.enabledCount > 0 && await hasPaks(g.id)) {
    throw new No(`${g.name} needs a mod loader before mods show. Nothing was started. gachamod-cli settings set loader on --game ${g.id} sets it up, or start the game with --without-mods`, "ask");
  }
  c.note(`Starting ${g.name}`);
  const { result: note, said, bad } = await inTurn(() => heard(() => play(g, bare, undefined, true)));
  if (bad.length) throw new No(bad.join("\n"));
  const notes = note ? [note, ...said] : said;
  return { text: lines(`${g.name} is starting${bare ? " without mods" : ""}`, ...notes), data: { game: g.id, withMods: !bare, notes } };
}

export async function reload(c: Ctx): Promise<Answer> {
  const g = await gameOf(c);
  if (!g.running) throw new No(`${g.name} isn't running. It loads your changes when it starts`);
  await dev.reload(g.id);
  return { text: `${g.name} is loading your changes`, data: { game: g.id } };
}
