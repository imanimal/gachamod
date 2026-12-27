// The command line's profiles. Owner: HOME/PROFILES area.
import { library, profiles, type GameState, type Profile } from "../lib/api";
import { deleteProfile, makeProfile, renameProfile, saveInto } from "../screens/profiles/actions";
import { loadProfiles, switchingNow, switchProfile } from "../screens/profiles/data";
import { No, heard, inTurn, lines, plural, table, type Answer, type Ctx } from "./answer";
import { readyGame } from "./games";
import { oneOf } from "./match";
import { modData, modRow, moved, movedData, movedText } from "./mods";
import { YES, need } from "./risks";

const data = (p: Profile) => ({ id: p.id, name: p.name, inUse: p.active, mods: p.modCount, hotkey: p.hotkey, hidden: p.hidden });
const row = (p: Profile) => `${p.id}  ${p.name}`;
async function named(c: Ctx, asked = c.args[0]!): Promise<{ g: GameState; list: Profile[]; p: Profile }> {
  const g = await readyGame(c), list = await loadProfiles(g.id);
  return { g, list, p: oneOf(list, asked, (x) => ({ id: String(x.id), name: x.name }), { what: "profile", show: row, where: "gachamod-cli profiles lists them." }) };
}
/** Run something of the app's that says in a toast when it fails. */
async function done<T>(job: () => Promise<T>): Promise<T> {
  const { result, bad } = await heard(job);
  if (bad.length) throw new No(bad.join("\n"));
  return result;
}

export async function list(c: Ctx): Promise<Answer> {
  const g = await readyGame(c), all = await loadProfiles(g.id);
  return {
    text: all.length ? table(all.map((p) => [p.active ? "*" : "", String(p.id), p.name, plural(p.modCount, "mod"), p.hotkey ?? "", p.hidden ? "hidden" : ""])) : `No profiles in ${g.name} yet. gachamod-cli profiles save <name> makes one from the mods that are on`,
    data: { game: g.id, profiles: all.map(data) },
  };
}

export async function show(c: Ctx): Promise<Answer> {
  const { g, p } = await named(c), ids = new Set(await profiles.members(p.id)), mods = (await library.list(g.id)).filter((m) => ids.has(m.id));
  return { text: lines(`${p.name}, ${plural(mods.length, "mod")}${p.active ? ", in use" : ""}`, ...mods.map((m) => `  ${modRow(m)}`)), data: { game: g.id, ...data(p), members: mods.map(modData) } };
}

export const change = (c: Ctx): Promise<Answer> => inTurn(async () => {
  const { g, list: all, p } = await named(c);
  if (p.active) return { text: `${p.name} is in use already`, data: { game: g.id, ...data(p), turnedOn: [], turnedOff: [] } };
  if (switchingNow()) throw new No("gachamod is switching profiles right now. Try again in a moment");
  const before = await library.list(g.id);
  await heard(() => switchProfile(g.id, p, all.find((x) => x.active) ?? null));
  const did = moved(before, await library.list(g.id));
  return { text: lines(`Switched to ${p.name}`, movedText(did) || "No mods needed changing"), data: { game: g.id, ...data({ ...p, active: true }), ...movedData(did) } };
});

export const save = (c: Ctx): Promise<Answer> => inTurn(async () => {
  const name = c.args[0]!.trim(), g = await readyGame(c), there = (await loadProfiles(g.id)).find((p) => p.name.toLowerCase() === name.toLowerCase());
  if (!name) throw new No("The name is empty", "arguments");
  if (there?.active) return { text: `${there.name} is in use, so it has the mods that are on already`, data: { game: g.id, ...data(there) } };
  if (there) {
    need(c.has, { flag: YES, text: `There's a profile called ${there.name} with ${plural(there.modCount, "mod")}. This puts the mods that are on now in place of those.` }, { game: g.id, wouldReplace: data(there) });
    await done(() => saveInto(g.id, there));
    const now = (await loadProfiles(g.id)).find((p) => p.name === there.name) ?? there;
    return { text: `${now.name} has the mods that are on now (${now.modCount})`, data: { game: g.id, ...data(now) } };
  }
  const p = await done(() => makeProfile(g.id, "now", name, {}));
  if (!p) throw new No("The profile wasn't made");
  return { text: `Made ${p.name} from the mods that are on (${p.modCount}), and it's in use`, data: { game: g.id, ...data(p) } };
});

export const rename = (c: Ctx): Promise<Answer> => inTurn(async () => {
  const { g, p } = await named(c), to = c.args[1]!.trim();
  if (!to) throw new No("The new name is empty", "arguments");
  await done(() => renameProfile(g.id, p, to));
  return { text: `Renamed ${p.name} to ${to}`, data: { game: g.id, ...data({ ...p, name: to }) } };
});

export const remove = (c: Ctx): Promise<Answer> => inTurn(async () => {
  const { g, list: all, p } = await named(c);
  need(c.has, { flag: YES, text: `This deletes the profile ${p.name} (${plural(p.modCount, "mod")}). The mods stay, and the profile can be put back for 30 days.${p.active ? " It's in use, so gachamod switches to the next one." : ""}` }, { game: g.id, wouldRemove: data(p) });
  const before = await library.list(g.id);
  await done(() => deleteProfile(g.id, p, all));
  const did = moved(before, await library.list(g.id));
  return { text: lines(`Deleted ${p.name}`, movedText(did)), data: { game: g.id, removed: data(p), ...movedData(did) } };
});
