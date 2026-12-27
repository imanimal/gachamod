// The way to everything the command line has no word for: the backend's own commands, by name. What the window would ask
// about first needs the same yes here, and some don't run from here at all (risks.ts). Owner: SYSTEM area.
import { cli, type CliCommand } from "../lib/api";
import { emitApp } from "../lib/store";
import { call } from "../lib/tauri";
import { profilesChanged } from "../screens/profiles/data";
import { No, inTurn, lines, table, type Answer, type Ctx } from "./answer";
import { isOwn, need, riskOf } from "./risks";

let known: Promise<CliCommand[]> | null = null;
const all = async () => (await (known ??= cli.commands().catch((e) => { known = null; throw e; }))).filter((x) => !isOwn(x.name));

const sign = (x: CliCommand) => `${x.name}${x.args.map((a) => ` ${a.name}=<${a.type}>`).join("")}`;
/** The first sentence of what the source says about it. */
const short = (about: string) => (/^.*?[.:](?=\s|$)/.exec(about)?.[0] ?? about).slice(0, 160);

export async function commands(c: Ctx): Promise<Answer> {
  const words = c.args.map((w) => w.toLowerCase()), some = (await all()).filter((x) => words.every((w) => `${x.name} ${x.about}`.toLowerCase().includes(w)));
  return {
    text: !some.length ? `Nothing in gachamod has "${c.args.join(" ")}" in it` : words.length ? some.map((x) => lines(sign(x), x.about && `    ${short(x.about)}`)).join("\n") : lines(table(some.map((x) => [x.name, short(x.about)])), "gachamod-cli commands <word> shows what they take"),
    data: { commands: some },
  };
}

/** Commands that only read: nothing has to look again after one. */
const READS = /(_get|_list|_status|_state|_info|_scan|_detect|_check|_tail|_history|_versions|_members|_snapshot|_inspect|_measure|_health|_plan|_question|_clis|_dir|_entries)$/;

export const run = (c: Ctx): Promise<Answer> => inTurn(async () => {
  const name = c.args[0]!, cmd = (await all()).find((x) => x.name === name);
  if (!cmd && !isOwn(name)) {
    const near = (await all()).filter((x) => name.split("_").some((w) => w.length > 3 && x.name.includes(w))).slice(0, 12);
    throw new No(lines(`gachamod has no command "${name}"`, near.length > 0 && `Maybe one of these: ${near.map((x) => x.name).join(", ")}`), "not_found");
  }
  const risk = riskOf(name, c.with);
  // a word the command doesn't have does nothing, whatever whoever typed it thinks it does
  const strange = Object.keys(c.with).filter((k) => !cmd!.args.some((a) => a.name === k));
  if (strange.length) throw new No(`${name} doesn't take ${strange.join(" and ")}: gachamod-cli call ${sign(cmd!)}`, "arguments", { takes: cmd!.args });
  if (risk) need(c.has, risk);
  const missing = cmd!.args.filter((a) => !(a.name in c.with) && !/left out$/.test(a.type)).map((a) => a.name);
  if (missing.length) throw new No(`${name} needs ${missing.join(" and ")}: gachamod-cli call ${sign(cmd!)}`, "arguments", { takes: cmd!.args });
  const answer = await call<unknown>(name, c.with);
  const game = c.with.game;
  if (typeof game === "string" && !READS.test(name)) { emitApp({ type: "library-refresh", game }); profilesChanged(game); }
  const data = answer instanceof ArrayBuffer ? { bytes: answer.byteLength } : answer ?? null;
  return { text: data === null ? "Done" : typeof data === "string" ? data : JSON.stringify(data, null, 2), data };
});
