// The command line's problems and fixes: what Mods, Problems shows, and what its buttons do. Owner: MODTOOLS area.
import { fixes, modKeys, modtools, type FixVotes, type GameState, type KeyClash, type ModHealthRow, type Problem } from "../lib/api";
import { failedNow, failedPref, isFailed, updateKey } from "../lib/failedFixes";
import { fixMods } from "../lib/fixes";
import { holdsNow, holdsPref } from "../lib/holds";
import { runJobs } from "../screens/fixes/run";
import { excludedMods } from "../screens/library/noAutoFix";
import { fileFix, fileKey } from "../screens/modtools/fixKinds";
import { applyFix, ignoredPref, shownProblems } from "../screens/modtools/problems";
import type { NewFixer } from "../screens/tools/FixerConfirm";
import { No, heard, inTurn, lines, plural, type Answer, type Ctx } from "./answer";
import { readyGame } from "./games";
import { modsOf, named } from "./mods";
import { TRUST } from "./risks";

/** A fix the command line can make: the others open a page, or need the player to pick which copy stays. */
const MAKES = new Set(["point", "off", "copies", "orfix", "declare", "endif", "rename", "key"]);
const canMake = (p: Problem) => !!p.fix && MAKES.has(p.fix.kind) && (p.fix.kind !== "key" || !!p.fix.to);
/** Nobody checked it, or the player said it doesn't work on this mod. */
const untestedFix = (g: GameState, modId: string, p: Problem) => fileFix(p, isFailed(failedNow(g.id), modId, fileKey(p.fix!))) !== "fix";

async function look(g: GameState) {
  await Promise.all([ignoredPref.ready, holdsPref.ready, failedPref.ready]);
  const [lint, health] = await Promise.all([modtools.lint(g.id), fixes.health(g.id)]);
  const ign = ignoredPref.get(), failed = failedNow(g.id);
  return {
    game: g, lint: lint.map((m) => ({ ...m, problems: shownProblems(ign, g.id, m) })).filter((m) => m.problems.length),
    broken: health.filter((h) => h.status !== "fixed" && !holdsNow(g.id)[h.modId]).map((h) => (isFailed(failed, h.modId, updateKey(h.swaps)) ? { ...h, reviewed: false } : h)),
  };
}
type Found = Awaited<ReturnType<typeof look>>;

const fixable = (h: ModHealthRow) => (h.status === "unfixable" ? !!h.tool && !h.needsAuthor : true);
/** What players say about a fix that didn't work for most of them. */
const fails = (v: FixVotes | null | undefined) => (v?.fails ? `. The fix didn't work for ${v.no} of ${v.yes + v.no} players` : "");
const healthWords = (h: ModHealthRow) => `${h.reasons.join(". ") || "Broken since a game update"}${h.needsAuthor ? ". Only the mod's author can fix this" : h.status === "unfixable" ? (h.tool ? `. Needs ${h.tool.name}, a program somebody else made` : ". No fix is known") : ""}${fails(h.votes)}`;

/** One entry a mod, whatever is wrong with it. */
function rows({ game, lint, broken }: Found) {
  const by = new Map<string, { id: string; name: string; on: boolean; problems: Array<{ what: string; bad: boolean; fix: "yes" | "untested" | "no" }> }>();
  const of = (id: string, name: string, on: boolean) => by.get(id) ?? by.set(id, { id, name, on, problems: [] }).get(id)!;
  for (const h of broken) of(h.modId, h.name, h.enabled).problems.push({ what: healthWords(h), bad: h.status !== "partly", fix: !fixable(h) ? "no" : h.reviewed ? "yes" : "untested" });
  for (const m of lint) for (const p of m.problems) of(m.modId, m.name, m.enabled).problems.push({ what: `${p.detail}${p.ini ? ` (${p.ini})` : ""}${fails(p.votes)}`, bad: p.severity === "bad", fix: !canMake(p) ? "no" : untestedFix(game, m.modId, p) ? "untested" : "yes" });
  return [...by.values()].sort((a, b) => Number(b.on) - Number(a.on) || a.name.localeCompare(b.name));
}

/** The free keys found for the mods of a clash that have to move. */
const free = (x: KeyClash) => x.keys.flatMap((k) => (k.moves && k.toLabel ? [{ mod: k.modId, name: k.name, from: k.label, to: k.toLabel }] : []));

export async function problems(c: Ctx): Promise<Answer> {
  const g = await readyGame(c);
  c.note("Looking through the mods");
  const [found, conflicts, clashes, { mods }] = await Promise.all([look(g), modtools.conflicts(g.id), modKeys.clashes(g.id), modsOf(g)]);
  const list = rows(found).filter((r) => mods.some((m) => m.id === r.id)), both = conflicts.filter((x) => !x.ignored);
  const how = { yes: "", untested: " (a fix nobody has checked: --untested)", no: " (no fix here)" };
  return {
    text: list.length || both.length || clashes.length ? lines(
      list.length > 0 && `${plural(list.length, "mod")} with problems in ${g.name}:`,
      ...list.flatMap((r) => [`  ${r.on ? "on " : "off"}  ${r.id}  ${r.name}`, ...r.problems.map((p) => `       ${p.what}${how[p.fix]}`)]),
      both.length > 0 && "Mods that change the same parts, so only one of them shows right:",
      ...both.map((x) => `  ${x.mods.map((m) => m.name).join(" and ")}`),
      clashes.length > 0 && "Keys more than one mod listens to:",
      ...clashes.map((x) => `  ${x.label}: ${[...new Set(x.keys.map((k) => k.name))].join(", ")}${x.fix === "check" ? " (working only while on screen ends it)" : ` (needs another key${free(x).map((f) => `, ${f.to} is free for ${f.name}`).join("")})`}`),
      list.some((r) => r.problems.some((p) => p.fix !== "no")) && "gachamod-cli fix <mod>, or fix --all",
    ) : `No problems in ${g.name}`,
    data: { game: g.id, mods: list, conflicts: both.map((x) => ({ character: x.character, mods: x.mods.map((m) => ({ id: m.modId, name: m.name })) })), keyClashes: clashes.map((x) => ({ key: x.label, endsWith: x.fix === "check" ? "only while on screen" : "another key", free: free(x), mods: [...new Set(x.keys.map((k) => k.name))] })) },
  };
}

export const fix = (c: Ctx): Promise<Answer> => inTurn(async () => {
  const g = await readyGame(c), { mods } = await modsOf(g), all = c.has("all"), picked = all ? mods : named(mods, c.args), ids = new Set(picked.map((m) => m.id));
  c.note("Looking through the mods");
  const before = await look(g), mine = { lint: before.lint.filter((m) => ids.has(m.modId)), broken: before.broken.filter((h) => ids.has(h.modId)) };
  if (!mine.lint.length && !mine.broken.length) return { text: all ? `No problems in ${g.name}` : "Nothing is wrong with that as far as gachamod can tell", data: { game: g.id, fixed: [], left: [] } };
  const untested = c.has("untested"), asked: NewFixer[] = [], said: string[] = [], bad: string[] = [];
  const run = async (job: () => Promise<unknown>) => { const h = await heard(job); said.push(...h.said); bad.push(...h.bad); };

  // what a game update broke. A fixer somebody else made runs only with the option that says so
  const update = mine.broken.filter((h) => fixable(h) && (h.reviewed || untested));
  if (update.length) {
    c.note(`Fixing ${plural(update.length, "mod")} for the game update`);
    await run(() => fixMods(g.id, update.map((h) => h.modId), !all, async (programs) => { asked.push(...programs); return c.has(TRUST); }));
  }
  // problems in the mods' own files
  if (all) {
    const leave = await excludedMods(g.id);
    const files = mine.lint.filter((m) => !leave.has(m.modId)).flatMap((m) => m.problems.filter((p) => canMake(p) && !untestedFix(g, m.modId, p)).map((p) => ({ m, p })));
    if (files.length) await run(() => runJobs(g.id, { files, updates: [] }, "fix"));
  }
  for (const m of mine.lint) for (const p of m.problems) if (canMake(p) && (untestedFix(g, m.modId, p) ? untested : !all)) await run(() => applyFix(g.id, m, p.fix!));

  const after = rows(await look(g)).filter((r) => ids.has(r.id)), was = rows({ ...before, ...mine } as Found);
  const left = new Map(after.map((r) => [r.id, r.problems.length])), fixed = was.filter((r) => (left.get(r.id) ?? 0) < r.problems.length);
  const programs = asked.map((p) => ({ name: p.name, by: p.by, page: p.url }));
  const text = lines(
    fixed.length ? `Fixed ${fixed.map((r) => r.name).join(", ")}. Undo puts the files back` : "Nothing was fixed",
    ...new Set(bad),
    after.length > 0 && "Still there:", ...after.flatMap((r) => [`  ${r.id}  ${r.name}`, ...r.problems.map((p) => `       ${p.what}${p.fix === "untested" && !untested ? " (--untested makes a fix nobody has checked)" : ""}`)]),
  );
  const data = { game: g.id, fixed: fixed.map((r) => ({ id: r.id, name: r.name })), left: after, errors: bad, programs };
  if (programs.length && !c.has(TRUST)) {
    throw new No(lines(text, `These programs would have to run on this PC, and gachamod didn't make them:`, ...programs.map((p) => `  ${p.name}${p.by ? ` by ${p.by}` : ""}: ${p.page}`), `If that's fine with the person whose PC this is, add --${TRUST}`), "ask", data);
  }
  if (!fixed.length && bad.length) throw new No(text, "failed", data);
  return { text, data };
});

