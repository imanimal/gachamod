// What a card in Mods > Problems says: what exactly is wrong, with the files, versions, parts and mods by name, and its button. Nothing
// a fix is decided by stands only in the details (owner, 2026-12-25: "say a thing is happening and then bury the details"). Owner: FIXES area.
import type { FixVotes, GameId, ModHealthRow, Problem } from "../../lib/api";
import { fixerName, onlyWrong, votesLine, type ModHealth } from "../../lib/fixes";
import { english, stops, t, tb, tn } from "../../lib/i18n";
import { oxford } from "../../lib/notes";
import type { IconName } from "../../ui/Icon";
import { versionLine } from "../browse/versions";
import { ELSEWHERE } from "../modtools/fixKinds";
import { fixHint, fixIcon, fixLabel } from "../modtools/problems";
import { countOf, mainOf, sharedNames, type Act, type Card, type KeysCard, type ModCard } from "./cards";
import type { NoUndo, Outcome } from "./made";

/** The check of a game update, as its card has it or as a mod's details do. */
type Broken = ModHealth | ModHealthRow;
/** The first line of a mod a game update broke, where the reasons don't say it themselves. */
function lead(r: Broken): string | null {
  if (r.failed) return t("You said the fix doesn't work here");
  if (r.tried && r.status === "unfixable" && !r.needsAuthor) {
    const tool = fixerName(r.tried.tool);
    return stops([r.tried.changed ? t("{tool} ran, and the mod is still broken", { tool }) : t("{tool} ran and found nothing to change", { tool }), t("The mod most likely needs an update from the author")]);
  }
  if (r.reasons.length && (onlyWrong(r) || r.needsAuthor || r.status === "partly")) return null;
  if (r.needsAuthor) return t("The game changed this model, so the author has to update the mod");
  if (r.status === "unfixable" && !r.tool) return t("A game update broke it, and nobody has a fix yet");
  return r.since ? t("Broken since the {version} update", { version: r.since }) : t("A game update broke it");
}
/** How many reasons stand in the sentence. The details list all of them when there are more. */
export const REASONS = 3;
/** What a game update did to a mod, and to which parts: never only that something is broken (owner, 2026-12-25). */
export function updateLine(r: Broken): string {
  // that a fixer may repair it is over once it ran
  const all = r.tried ? r.reasons.filter((x) => !/^A free program/.test(english(x))) : r.reasons;
  const why = all.slice(0, REASONS).map((x) => tb(x)), more = all.length - why.length;
  return stops([lead(r), ...why, more > 0 && t("and {n} more", { n: more })].filter((x): x is string => !!x));
}

/** What is wrong in a mod's files: the check's own words, with the files, sections and versions by name. */
export const fileLine = (p: Problem): string => (p.fix?.kind === "version" ? versionLine(p.fix, true) : tb(p.detail));

/** How the fix the card's button makes went for other players. */
const votesOf = (c: Card): FixVotes | null | undefined => (c.type === "mod" && (c.act === "fix" || c.act === "try" || c.act === "again") ? (mainOf(c) ?? c.health)?.votes : null);

/** The card's sentence: about what its button does something about, else the worst of what's wrong. That the fix didn't work for most
 *  players comes after it. */
export function cardLine(c: Card): string {
  const v = votesOf(c), n = v ? v.yes + v.no : 0;
  return v?.fails ? stops([wrongLine(c), tn(n, "The fix didn't work for {no} of {n} player", "The fix didn't work for {no} of {n} players", { no: v.no })]) : wrongLine(c);
}
function wrongLine(c: Card): string {
  if (c.type === "conflict") {
    // the parts by their names, or by their hashes when the mods don't name them
    const names = sharedNames(c.group), parts = names.length ? oxford(names, 5) : oxford(c.group.hashes, 3), character = c.group.character;
    const what = names.length ? (c.mods.length === 2 ? t("Both change {parts}", { parts }) : t("All of them change {parts}", { parts }))
      : !parts ? (character ? t("They change the same parts of {character}", { character }) : t("They change the same parts"))
      : character ? t("They change the same parts of {character}: {parts}", { character, parts }) : t("They change the same parts: {parts}", { parts });
    return stops([t("Only one of these can show right"), what]);
  }
  if (c.type === "keys") {
    const n = c.clashes.length, all = c.clashes.flatMap((x) => x.keys), keys = oxford(c.clashes.map((x) => x.label), 4);
    // several keys: the mods they reach, else each toggle by its name
    const list = oxford([...new Set(all.map((k) => (n > 1 ? k.name : t("{toggle} in {mod}", { toggle: k.what, mod: k.name }))))], 4);
    return c.clashes[0]?.fix === "check" || c.mods.length < 2 ? tn(n, "{keys} also works while somebody else is on screen: {list}", "{keys} also work while somebody else is on screen: {list}", { keys, list })
      : tn(n, "{keys} changes all of these at once: {list}", "{keys} change all of these at once: {list}", { keys, list });
  }
  const p = mainOf(c);
  if (!p) return c.health ? updateLine(c.health) : "";
  // an outfit and a weapon to pick are two choices of one card
  return p.fix?.kind === "version" ? stops(versionsOf(c).map(fileLine)) : fileLine(p);
}
/** Why a mod doesn't work in the game, for the triangle on its card. */
export function troubleLine(c: ModCard): string {
  if (c.health && c.health.status !== "partly") return updateLine(c.health);
  const p = c.lint?.problems.find((x) => x.severity === "bad");
  return p ? fileLine(p) : cardLine(c);
}
const versionsOf = (c: ModCard) => (c.lint?.problems ?? []).filter((x) => x.fix?.kind === "version");
/** What else is wrong with the mod, besides what the sentence says. */
export function moreLine(c: ModCard): string | null {
  const n = countOf(c) - (mainOf(c)?.fix?.kind === "version" ? versionsOf(c).length : 1);
  return n > 0 ? tn(n, "{n} more problem", "{n} more problems") : null;
}

/** The free keys the button gives, by mod: "Dress: Ctrl+F8 instead of J". */
export const newKeys = (c: KeysCard): string => stops(c.mods.flatMap((m) => {
  const mine = c.clashes.flatMap((x) => x.keys).filter((k) => k.modId === m.modId && k.moves && k.toLabel);
  return mine.length ? [t("{mod}: {keys}", { mod: m.name, keys: oxford([...new Set(mine.map((k) => t("{new} instead of {old}", { new: k.toLabel!, old: k.label })))], 6) })] : [];
}));

/** The way elsewhere of a "go" card. */
export const goOf = (c: Card): Problem | undefined => (c.type === "mod" ? c.lint?.problems.find((p) => p.fix && ELSEWHERE.has(p.fix.kind)) : undefined);

/** The card's button. */
export function actWords(game: GameId, c: Card): { label: string; icon: IconName; title: string } {
  const go = goOf(c), v = votesOf(c), said = votesLine(v), plus = (title: string) => (said ? stops([title, said]) : title);
  const act: Record<Act, () => { label: string; icon: IconName; title: string }> = {
    fix: () => ({ label: t("Fix"), icon: "wand", title: plus(t("Makes the checked fix. Undo puts the files back")) }),
    back: () => ({ label: t("Take back"), icon: "undo", title: t("Takes back what an earlier gachamod fix got wrong. The rest of the mod stays as it is") }),
    try: () => ({ label: t("Try a fix"), icon: "wand", title: v?.fails ? t("{text}. Undo puts the files back", { text: said! }) : plus(t("Nobody has checked this fix on a mod like this one. Undo puts the files back")) }),
    update: () => ({ label: t("Get the update"), icon: "update", title: t("The author has a newer file, which most likely fixes this") }),
    choose: () => c.type === "keys" ? { label: t("Change a key"), icon: "keyboard", title: t("Shows the mods, to give one another key") }
      : mainOf(c as ModCard)?.fix?.kind === "key" ? { label: t("Change a key"), icon: "keyboard", title: t("Opens the details, to press the new key") }
      : c.type === "conflict" ? { label: t("Choose one"), icon: "check", title: t("Shows the mods side by side, to keep one of them on") }
      : { label: t("Choose a version"), icon: "layers", title: t("Shows what there is, to pick the one that stays on") },
    go: () => { const f = go!.fix!; return { label: fixLabel(game, f), icon: fixIcon(game, f), title: fixHint(game, f) }; },
    download: () => ({ label: t("Download again"), icon: "install", title: t("Download this mod from GameBanana again, which can bring back a missing file. The mod's settings stay") }),
    // nobody hears of an update to a mod without a page
    wait: () => (c.type === "mod" && !(c.mod?.source ?? c.lint?.source) ? (c.on ? { label: t("Turn off"), icon: "bell-off", title: t("Turns the mod off and hides it here. Undo turns it back on") }
      : { label: t("Hide"), icon: "bell-off", title: t("Hides the mod here. Show again is under Ignored") }) : c.on ? { label: t("Turn off and wait"), icon: "bell-off", title: t("Turns the mod off and hides it here until the author updates it. Undo turns it back on") }
      : { label: t("Wait for an update"), icon: "bell-off", title: t("Hides the mod here until the author updates it") }),
    again: () => ({ label: t("Try again"), icon: "wand", title: plus(t("This fix didn't help before. Undo puts the files back")) }),
    gate: () => ({ label: t("Only while on screen"), icon: "eye", title: t("The keys then work only while the mod's own character is on screen. Undo puts the files back") }),
    free: () => ({ label: t("Use a free key"), icon: "keyboard", title: t("{text}. Undo puts the files back", { text: newKeys(c as KeysCard) }) }),
    open: () => ({ label: t("Details"), icon: "info", title: t("What's wrong and what you can do") }),
  };
  return act[c.act]();
}

export const outcomeWords = (o: Outcome): { label: string; tone: "ok" | "warn" | "bad" | "muted"; title: string } => ({
  worked: { label: t("Fixed"), tone: "ok" as const, title: t("gachamod finds nothing wrong any more. Look at the mod in game") },
  still: { label: t("Still broken"), tone: "bad" as const, title: t("The files changed, and the mod is still broken") },
  nothing: { label: t("Nothing changed"), tone: "muted" as const, title: t("The fixer ran and found nothing to change") },
  undone: { label: t("Undone"), tone: "muted" as const, title: t("The files are as they were before the fix") },
  wrong: { label: t("Doesn't work"), tone: "warn" as const, title: t("You said this fix doesn't work, so it isn't offered as a checked one for this mod") },
})[o];

export const noUndoWords = (n: NoUndo): { label: string; title: string } => ({
  gone: { label: t("The backup is gone"), title: t("The backup was deleted under Settings › Storage, so this can't be undone here") },
  moved: { label: t("The files moved since"), title: t("The mod was split, combined with another or had a part turned off, so the old files don't fit it any more") },
  updated: { label: t("The mod was updated since"), title: t("The old files are from before the update. Changes in the mod's details can still put them back") },
  removed: { label: t("Not installed any more"), title: t("The mod isn't in your library") },
})[n];
