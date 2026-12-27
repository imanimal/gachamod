// gachamod's side of the command line, in the window's page: what comes in from gachamod-cli (src-tauri cli.rs) goes to the
// function for it, and the answer goes back. The page does this whether or not anybody sees it: without a window it's
// made hidden for this. docs/cli.md says what each word does. Owner: SYSTEM area.
import { cli, type CliAsk } from "../lib/api";
import { entries, redo, undo } from "../lib/history";
import { english, stops } from "../lib/i18n";
import { inTauri } from "../lib/tauri";
import { No, errorWords, heard, inTurn, lines, type Answer, type Ctx } from "./answer";
import * as bring from "./bring";
import * as games from "./games";
import * as health from "./health";
import * as mods from "./mods";
import * as online from "./online";
import * as profiles from "./profiles";
import * as raw from "./raw";
import * as settings from "./settings";

const back = (which: "undo" | "redo") => (): Promise<Answer> => inTurn(async () => {
  const from = which === "undo" ? "done" : "undone";
  // the list has the newest first; what was undone last is the one redo makes again
  const list = entries().filter((e) => e.state === from), e = which === "undo" ? list[0] : list[list.length - 1];
  if (!e) throw new No(`Nothing to ${which}. gachamod remembers changes only while the window is open, or for half an hour after the last command without one`, "not_found");
  const { result, said, bad } = await heard(() => (which === "undo" ? undo() : redo()));
  if (!result) throw new No(bad.join("\n") || "gachamod is still on the last one. Try again in a moment");
  const what = english(e.label), more = said.filter((s) => !/^Undone: /.test(s) && s !== `${english(e.brief ?? e.label)}.`);
  return { text: lines(which === "undo" ? `Took back: ${what}` : `Made again: ${what}`, ...more, ...bad), data: { what, notes: more, problems: bad } };
});

const VERBS: Record<string, (c: Ctx) => Promise<Answer>> = {
  status: games.status, "games list": games.gamesList, "games use": games.gamesUse, play: games.playGame, reload: games.reload,
  "mods list": mods.list, "mods show": mods.show, "mods on": mods.flip(true), "mods off": mods.flip(false), "mods remove": mods.remove, "mods move": mods.move, "mods rename": mods.rename,
  "toggles list": mods.toggles, "toggles set": mods.setToggle,
  search: online.search, page: online.page, install: online.install,
  "downloads list": online.downloads, "downloads pick": online.pickParts, "downloads cancel": online.cancel, "downloads retry": online.retry,
  "updates list": online.updates, "updates check": online.checkUpdates, "updates get": online.getUpdates,
  "profiles list": profiles.list, "profiles show": profiles.show, "profiles switch": profiles.change, "profiles save": profiles.save, "profiles rename": profiles.rename, "profiles remove": profiles.remove,
  problems: health.problems, fix: health.fix,
  "import list": bring.list, "import bring": bring.bring,
  "settings list": settings.list, "settings get": settings.get, "settings set": settings.set,
  undo: back("undo"), redo: back("redo"),
  commands: raw.commands, call: raw.run,
};
export const verbs = () => Object.keys(VERBS);

/** Do what was typed. Never throws: what went wrong is an answer too. */
export async function answer(a: Omit<CliAsk, "id">, note: (text: string) => void = () => {}, gone: AbortSignal = new AbortController().signal) {
  const opts = a.opts ?? {}, given = opts.with;
  const c: Ctx = {
    args: a.args, note, gone,
    has: (name) => opts[name] === true,
    opt: (name) => (typeof opts[name] === "string" ? (opts[name] as string) : undefined),
    with: given && typeof given === "object" && !Array.isArray(given) ? given as Record<string, unknown> : {},
  };
  try {
    const verb = Object.hasOwn(VERBS, a.verb) ? VERBS[a.verb] : undefined;
    if (!verb) throw new No(`This gachamod doesn't know "${a.verb}". Close gachamod and open it again if it was just updated`, "arguments");
    const r = await verb(c);
    return { say: "done" as const, text: r.text, data: r.data };
  } catch (e) {
    const no = e instanceof No ? e : new No(stops([errorWords(e)]));
    return { say: "failed" as const, text: no.message, why: no.why, data: no.data };
  }
}

let serving = false;
/** Listen for as long as the page is there. */
export async function serve() {
  // once: React runs an effect twice while gachamod is built for development, and each listener would do the work
  if (!inTauri() || serving) return;
  serving = true;
  const open = new Map<number, AbortController>();
  await cli.onAsk(({ id, ...a }) => {
    const stop = new AbortController();
    open.set(id, stop);
    void answer(a, (text) => void cli.say(id, { say: "note", text }).catch(() => {}), stop.signal)
      .then((said) => cli.say(id, said)).catch((e: unknown) => console.error("command line:", e)).finally(() => open.delete(id));
  });
  await cli.onGone(({ id }) => open.get(id)?.abort());
  await cli.ready();
}
