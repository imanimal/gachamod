// The command line's mods: list, show, on, off, remove, move, rename, and the toggles inside them. Each change goes through
// the functions a click in Mods uses, so sub-mods, one skin per character, in-game switching and Undo work the same.
// Owner: LIBRARY area.
import { characters, library, modtools, profiles, type GameState, type ModEntry, type VarInfo } from "../lib/api";
import { adultView, isAdult } from "../lib/adult";
import { record } from "../lib/history";
import { t } from "../lib/i18n";
import { fineModsPref, nsfwPref, ratingChoicesPref } from "../lib/prefs";
import { reloadLive } from "../screens/ingame/data";
import { noteSwap, renameMod, setCharacter } from "../screens/library/actions";
import { removeMods, toggleMods } from "../screens/library/data";
import { askOverlap } from "../screens/library/overlap";
import { modAdult } from "../screens/library/Preview";
import { trashDaysPref, unsourcedPref } from "../screens/settings/automatic";
import { keysChanged } from "../ui/KeyEditor";
import { No, heard, inTurn, lines, plural, size, table, type Answer, type Ctx } from "./answer";
import { readyGame } from "./games";
import { fits, oneOf } from "./match";
import { YES, need } from "./risks";

const scanned = new Set<string>();
/** A game's mods, without the ones Mods for adults hides. The folder is read once: from then on gachamod watches it. */
export async function modsOf(g: GameState): Promise<{ mods: ModEntry[]; hidden: number }> {
  // until the choices are read, everything that could be for adults counts as hidden
  await Promise.all([nsfwPref.ready, ratingChoicesPref.ready, fineModsPref.ready]);
  let all: ModEntry[];
  if (scanned.has(g.id)) all = await library.list(g.id);
  else { all = await library.scan(g.id); scanned.add(g.id); }
  const mods = all.filter((m) => !hides(m));
  return { mods, hidden: all.length - mods.length };
}
const hides = (m: ModEntry) => { const a = modAdult(m); return isAdult(a) && adultView(a) === "hide"; };

const thing = (m: ModEntry) => ({ id: m.id, name: m.name, more: [m.character, m.folder, m.source?.submitter, m.tags.join(" ")].filter(Boolean).join(" ") });
const cells = (m: ModEntry) => [m.enabled ? "on" : "off", m.id, m.name, m.character ?? "", m.updateAvailable ? "has an update" : ""];
export const modRow = (m: ModEntry) => [...cells(m).slice(0, 3), m.character ? `(${m.character})` : ""].join("  ").trimEnd();
/** A mod in a list. What is usual is left out: a big library is a lot to read for a chatbot. */
export const modData = (m: ModEntry) => ({
  id: m.id, name: m.name, character: m.character, on: m.enabled, ...(m.source && { gamebanana: m.source.modId }), ...(m.updateAvailable && { update: true }), ...(m.parent && { partOf: m.parent }),
});
/** Everything about one. */
const allData = (m: ModEntry) => ({
  id: m.id, name: m.name, character: m.character, on: m.enabled, version: m.version, tags: m.tags, favorite: m.favorite, adult: isAdult(modAdult(m)),
  bytes: m.sizeBytes, folder: m.path, gamebanana: m.source?.modId ?? null, link: m.source?.url ?? null, by: m.source?.submitter ?? null, update: m.updateAvailable, partOf: m.parent ?? null,
});

export const named = (list: ModEntry[], asked: string[]) => [...new Set(asked.map((a) => oneOf(list, a, thing, { what: "mod", show: modRow, where: "gachamod-cli mods lists them." })))];

export async function list(c: Ctx): Promise<Answer> {
  const g = await readyGame(c), { mods, hidden } = await modsOf(g), asked = c.args.join(" "), who = c.opt("character")?.toLowerCase();
  const some = (asked ? mods.filter((m) => fits([m], asked, thing).length) : mods)
    .filter((m) => (!who || (m.character ?? "").toLowerCase().includes(who)) && (!c.has("on") || m.enabled) && (!c.has("off") || !m.enabled))
    .sort((a, b) => (a.character ?? "~").localeCompare(b.character ?? "~") || a.name.localeCompare(b.name));
  const all = some.length === mods.length;
  return {
    text: !some.length && asked ? `No mod in ${g.name} goes by "${asked}". gachamod-cli help mods says what else mods can do` : lines(
      all ? `${plural(mods.length, "mod")} in ${g.name}, ${mods.filter((m) => m.enabled).length} on` : `${some.length} of ${plural(mods.length, "mod")} in ${g.name}`,
      hidden > 0 && `${hidden} more hidden by your Mods for adults setting`,
      table(some.map(cells)),
    ),
    data: { game: g.id, total: mods.length, hidden, mods: some.map(modData) },
  };
}

export async function show(c: Ctx): Promise<Answer> {
  const g = await readyGame(c), [m] = named((await modsOf(g)).mods, c.args) as [ModEntry];
  const [inside, all] = await Promise.all([modtools.inspect(g.id, m.id).catch(() => null), profiles.list(g.id).catch(() => [])]);
  const inProfiles = (await Promise.all(all.map(async (p) => ((await profiles.members(p.id)).includes(m.id) ? p.name : null)))).filter((n): n is string => !!n);
  const toggles = inside?.vars.filter((v) => v.persist) ?? [], problems = inside?.problems.filter((p) => p.severity !== "info") ?? [];
  return {
    text: lines(
      `${m.name}${m.character ? ` (${m.character})` : ""}, ${m.enabled ? "on" : "off"}`,
      `id: ${m.id}`,
      m.version && `version: ${m.version}`,
      m.source && `page: ${m.source.url}${m.source.submitter ? ` by ${m.source.submitter}` : ""}`,
      m.updateAvailable && "has an update",
      `folder: ${m.path} (${size(m.sizeBytes)})`,
      m.tags.length > 0 && `tags: ${m.tags.join(", ")}`,
      m.notes && `note: ${m.notes}`,
      inProfiles.length > 0 && `profiles: ${inProfiles.join(", ")}`,
      toggles.length > 0 && `toggles: ${toggles.map((v) => v.label).join(", ")}`,
      inside && inside.conflicts.length > 0 && `changes the same parts as: ${inside.conflicts.map((x) => x.name).join(", ")}`,
      ...problems.map((p) => `problem: ${p.detail}`),
    ),
    data: { ...allData(m), game: g.id, note: m.notes, profiles: inProfiles, toggles: toggles.map(toggleData), clashesWith: inside?.conflicts.map((x) => ({ id: x.modId, name: x.name })) ?? [], problems: problems.map((p) => ({ what: p.detail, bad: p.severity === "bad" })) },
  };
}

// ── on and off ──

export interface Moved { on: ModEntry[]; off: ModEntry[] }
/** What turned on and off between two looks at a game's mods. */
export function moved(before: ModEntry[], after: ModEntry[]): Moved {
  const was = new Map(before.map((m) => [m.id, m.enabled])), now = after.filter((m) => was.get(m.id) !== m.enabled);
  return { on: now.filter((m) => m.enabled), off: now.filter((m) => !m.enabled && was.has(m.id)) };
}
const names = (list: ModEntry[]) => (list.length > 12 ? `${list.slice(0, 12).map((m) => m.name).join(", ")}, and ${list.length - 12} more` : list.map((m) => m.name).join(", "));
export const movedText = (m: Moved) => lines(m.on.length > 0 && `Turned on ${names(m.on)}`, m.off.length > 0 && `Turned off ${names(m.off)}`);
export const movedData = (m: Moved) => ({ turnedOn: m.on.map(modData), turnedOff: m.off.map(modData) });

export const flip = (on: boolean) => (c: Ctx): Promise<Answer> => inTurn(async () => {
  const g = await readyGame(c), before = (await modsOf(g)).mods, picked = named(before, c.args), ids = picked.filter((m) => m.enabled !== on).map((m) => m.id);
  if (!ids.length) return { text: `${names(picked)}: ${on ? "on" : "off"} already`, data: { game: g.id, turnedOn: [], turnedOff: [], notes: [] } };
  // which of them switch in the running game decides what else goes off
  await reloadLive(g.id);
  const all = await library.list(g.id), going = all.filter((m) => ids.includes(m.id));
  const others = !on ? undefined : c.has("with-others") ? false : (await askOverlap(g.id, going, all))?.turnOffOthers;
  const { result: change } = await heard(() => toggleMods(g.id, ids, on, all, others, false));
  noteSwap(g.id, ids, on, all, change, others);
  const did = moved(all, change.changed), notes = change.notes;
  return { text: lines(movedText(did) || "Nothing changed", ...notes), data: { game: g.id, ...movedData(did), notes } };
});

// ── removing ──

/** What becomes of a removed mod's files (library/data.ts removeMods). */
function fate(m: ModEntry): { text: string; back: boolean } {
  const days = trashDaysPref.get();
  if (days > 0) return { text: `the files stay in gachamod's trash for ${plural(days, "day")}`, back: true };
  if (m.source) return { text: "the files are deleted after 10 minutes. Undo puts it back until then, and downloads it again from GameBanana after that", back: true };
  if (unsourcedPref.get() !== "delete") return { text: "the files go to the Recycle Bin after 10 minutes, and undo works until then", back: true };
  return { text: "the files are deleted for good, and undo can't bring them back", back: false };
}

export const remove = (c: Ctx): Promise<Answer> => inTurn(async () => {
  const g = await readyGame(c), picked = named((await modsOf(g)).mods, c.args);
  await Promise.all([trashDaysPref.ready, unsourcedPref.ready]);
  const would = picked.map((m) => ({ ...modData(m), undo: fate(m).back }));
  need(c.has, { flag: YES, text: lines(`This removes ${plural(picked.length, "mod")} from ${g.name}:`, ...picked.map((m) => `  ${modRow(m)}, ${size(m.sizeBytes)}: ${fate(m).text}`)) }, { game: g.id, wouldRemove: would });
  const { result: change, bad } = await heard(() => removeMods(g.id, picked, true));
  const gone = picked.filter((m) => change.removed.includes(m.id));
  if (!gone.length) throw new No(bad.join("\n") || "Nothing was removed");
  return { text: lines(`Removed ${names(gone)}`, ...bad), data: { game: g.id, removed: gone.map((m) => ({ ...modData(m), undo: fate(m).back })), notes: change.notes } };
});

// ── details ──

/** Run a change of details that says in a toast when it fails. */
async function details(g: GameState, picked: ModEntry[], job: () => Promise<boolean>, done: (now: ModEntry[]) => string): Promise<Answer> {
  const { bad } = await heard(job);
  if (bad.length) throw new No(bad.join("\n"));
  const ids = new Set(picked.map((m) => m.id)), now = (await library.list(g.id)).filter((m) => ids.has(m.id));
  return { text: done(now), data: { game: g.id, mods: now.map(modData) } };
}

export const move = (c: Ctx): Promise<Answer> => inTurn(async () => {
  const to = c.opt("to");
  if (!to) throw new No("Say where to: gachamod-cli mods move <mod> --to <character>", "arguments");
  const g = await readyGame(c), picked = named((await modsOf(g)).mods, c.args);
  const who = oneOf(await characters.list(g.id), to, (x) => ({ id: x.name, name: x.name }), { what: "character", show: (x) => x.name, where: `gachamod-cli call characters_list game=${g.id} lists them.` });
  return details(g, picked, () => setCharacter(g.id, picked, who.name, true), () => `${names(picked)}: under ${who.name} now`);
});

export const rename = (c: Ctx): Promise<Answer> => inTurn(async () => {
  const g = await readyGame(c), [m] = named((await modsOf(g)).mods, [c.args[0]!]) as [ModEntry], to = c.args[1]!.trim();
  if (!to) throw new No("The new name is empty", "arguments");
  return details(g, [m], () => renameMod(g.id, m, to), () => `Renamed ${m.name} to ${to}`);
});

// ── toggles ──

const valueName = (v: VarInfo, value: string) => (v.kind === "switch" ? (value === "1" ? "on" : "off") : v.names?.[value] ?? value);
const valueOf = (v: VarInfo) => v.current ?? v.default ?? v.values[0] ?? "0";
const toggleData = (v: VarInfo) => ({ toggle: v.label, variable: v.var, file: v.ini, value: valueOf(v), means: valueName(v, valueOf(v)), values: v.values.map((x) => ({ value: x, means: valueName(v, x) })) });

async function togglesOf(c: Ctx) {
  const g = await readyGame(c), [m] = named((await modsOf(g)).mods, [c.args[0]!]) as [ModEntry];
  return { g, m, vars: (await modtools.inspect(g.id, m.id)).vars.filter((v) => v.persist) };
}

export async function toggles(c: Ctx): Promise<Answer> {
  const { g, m, vars } = await togglesOf(c);
  return {
    text: vars.length ? lines(`Toggles of ${m.name}:`, table(vars.map((v, i) => [`  ${i + 1}`, v.label, valueName(v, valueOf(v)), `(${v.values.map((x) => (valueName(v, x) === x ? x : v.kind === "switch" ? valueName(v, x) : `${x} = ${valueName(v, x)}`)).join(", ")})`])))
      : `${m.name} has no toggles gachamod can set`,
    data: { game: g.id, mod: { id: m.id, name: m.name }, toggles: vars.map((v, i) => ({ number: i + 1, ...toggleData(v) })) },
  };
}

export const setToggle = (c: Ctx): Promise<Answer> => inTurn(async () => {
  const { g, m, vars } = await togglesOf(c), [, asked, wanted] = c.args as [string, string, string];
  if (!vars.length) throw new No(`${m.name} has no toggles gachamod can set`, "not_found");
  const number = /^\d+$/.test(asked) ? vars[Number(asked) - 1] : undefined;
  const v = number ?? oneOf(vars, asked, (x) => ({ id: `${x.ini}:${x.var}`, name: x.label, more: x.var }), { what: "toggle", show: (x) => `${x.label} (${x.ini}:${x.var})`, where: `gachamod-cli toggles ${m.id} lists them.` });
  const low = wanted.trim().toLowerCase();
  const value = v.kind === "switch" ? ({ on: "1", off: "0", yes: "1", no: "0", true: "1", false: "0", "1": "1", "0": "0" } as Record<string, string>)[low]
    : v.values.find((x) => x === low) ?? v.values.find((x) => (v.names?.[x] ?? "").toLowerCase() === low);
  if (value === undefined) throw new No(`${v.label} takes ${v.values.map((x) => valueName(v, x)).join(", ")}`, "arguments", toggleData(v));
  const was = valueOf(v);
  if (value !== was) {
    const put = async (x: string) => { try { await modtools.setVar(g.id, m.id, { ini: v.ini, var: v.var, value: x }); } finally { keysChanged(g.id, m.id); } };
    await put(value);
    record({ label: t("Set {option} of {mod} to {value}", { option: v.label, mod: m.name, value: valueName(v, value) }), brief: t("Changed a toggle of the mod"), undo: () => put(was), redo: () => put(value) }, true);
  }
  return { text: `${v.label} of ${m.name}: ${valueName(v, value)}`, data: { game: g.id, mod: { id: m.id, name: m.name }, ...toggleData({ ...v, current: value }), was } };
});

