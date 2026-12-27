// Why a mod doesn't show in the game, for the help window (NotShowing.tsx): one function per reason, which says it with the button
// that solves it, or null when that isn't it. OF_THE_GAME counts for every mod, OF_THE_MOD for the one picked. A new reason is a
// function here and its place in one of the two lists; what it needs to know goes into Facts. Owner: SHELL area.
import type { GameState, ModEntry } from "../lib/api";
import { gameName, gameShort, loadsItself, needsPakLoader } from "../lib/games";
import { stops, t } from "../lib/i18n";
import { askToInstall, lackOf } from "../lib/needs";
import { modOutfit } from "../lib/outfits";
import { reloadInGame } from "../lib/reload";
import { runningOf } from "../lib/running";
import { go } from "../lib/store";
import type { IconName } from "../ui/Icon";
import type { Card, ModCard } from "../screens/fixes/cards";
import { cardLine, fileLine } from "../screens/fixes/words";
import { restartWithMods } from "../screens/home/PlayButton";
import { openDetails, setOn } from "../screens/library/actions";
import { libKind } from "../screens/library/kinds";
import { problemsRoute } from "../screens/library/problemsPlace";
import { askPakLoader } from "../screens/settings/PakLoader";

export interface Facts {
  game: GameState;
  mods: ModEntry[];
  /** The loader folder XXMI Launcher has for the game, null when it has none or isn't here. */
  xxmiFolder: string | null;
  /** The game runs and hasn't read the last changes. */
  waits: boolean;
  /** The characters the running game shows, null when gachamod can't tell. */
  onScreen: string[] | null;
}
export interface ModFacts extends Facts {
  mod: ModEntry;
  /** What Problems has about the mod, worst first. `aside`: the player set it aside there. */
  cards: Card[];
  aside: boolean;
}
export interface Answer {
  say: string;
  /** `leaves`: it goes somewhere else, so the window closes. */
  button?: { label: string; icon: IconName; run: () => void; leaves?: boolean };
}

const same = (a: string | null | undefined, b: string | null | undefined) => !!a && !!b && a.toLowerCase() === b.toLowerCase();
const folder = (dir: string) => dir.trim().replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();

/** The mods to pick from: the newest first, and what never shows by itself (libraries like RabbitFX, tools, UI) at the end. */
const helps = (m: ModEntry) => !m.character && ["tool", "ui"].includes(libKind(m));
export const toPick = (mods: readonly ModEntry[]) => [...mods].sort((a, b) => Number(helps(a)) - Number(helps(b)) || b.installedAt - a.installedAt);

// ── the game ──

export function notSetUp({ game }: Facts): Answer | null {
  const lack = lackOf(game);
  if (!lack) return null;
  return {
    say: lack === "gone" ? t("{game}'s Mods folder isn't there right now", { game: gameName(game) }) : t("{game} isn't set up for mods yet", { game: gameName(game) }),
    button: { label: t("Set up {game}", { game: gameShort(game) }), icon: "zap", run: () => askToInstall(game.id) },
  };
}

export function noMods({ game, mods }: Facts): Answer | null {
  if (mods.length || lackOf(game)) return null;
  return { say: t("No mods are installed for {game}", { game: gameName(game) }), button: { label: t("Browse mods"), icon: "browse", run: () => go("browse"), leaves: true } };
}

/** The game's own loader for mods, which the player gets (Neverness). */
export function noLoader({ game }: Facts): Answer | null {
  if (!needsPakLoader(game) || game.loaderSeen || lackOf(game)) return null;
  return { say: t("{game} only loads mods with a mod loader, and the game's folder has none", { game: gameName(game) }), button: { label: t("Set up {game}", { game: gameShort(game) }), icon: "zap", run: () => void askPakLoader(game, false) } };
}

export function otherFolder({ game, xxmiFolder }: Facts): Answer | null {
  if (!xxmiFolder || !game.importerDir || game.viaXxmi || folder(xxmiFolder) === folder(game.importerDir)) return null;
  return {
    say: t("XXMI Launcher loads mods from {folder}, but gachamod puts them in {mods}", { folder: `${xxmiFolder}\\Mods`, mods: game.modsDir ?? game.importerDir }),
    button: { label: t("Change the folder"), icon: "folder", run: () => go({ view: "settings", section: "games" }), leaves: true },
  };
}

/** It runs, and none of the mods is in it (lib/running.ts). */
export function runsWithout({ game }: Facts): Answer | null {
  const without = runningOf(game)?.without, name = { game: gameName(game) };
  if (!without) return null;
  if (without === "old") return { say: t("{game} was updated, and the mod loader doesn't know the new version yet. Your mods work again once the loader is updated", name) };
  return {
    say: without === "outside" ? t("{game} runs without your mods, because it wasn't started here", name) : t("{game} runs without your mods, because the mod loader didn't start with it", name),
    button: { label: t("Restart with mods"), icon: "refresh", run: () => void restartWithMods(game.id) },
  };
}

export const OF_THE_GAME = [notSetUp, noMods, noLoader, otherFolder, runsWithout];

// ── the mod ──

export function isOff({ game, mod, mods }: ModFacts): Answer | null {
  if (mod.enabled) return null;
  const other = mods.find((m) => m.enabled && m.id !== mod.id && !m.parent && same(m.character, mod.character));
  return {
    say: other ? t("{mod} is off. {character} wears {other}", { mod: mod.name, character: mod.character!, other: other.name }) : t("{mod} is off", { mod: mod.name }),
    button: { label: t("Turn it on"), icon: "power", run: () => void setOn(game.id, [mod], true) },
  };
}

/** Another mod that is on changes the same parts, so the game shows one of them. */
export function hiddenBy({ game, mod, mods, cards }: ModFacts): Answer | null {
  if (!mod.enabled) return null;
  const ids = new Set(cards.flatMap((c) => (c.type === "conflict" ? c.mods.map((m) => m.modId) : [])));
  const other = mods.find((m) => m.enabled && m.id !== mod.id && ids.has(m.id));
  if (!other) return null;
  return {
    say: t("{other} is on too and changes the same parts, so the game shows only one of them", { other: other.name }),
    button: { label: t("Turn the other off"), icon: "power", run: () => void setOn(game.id, [other], false) },
  };
}

export function hasProblem({ mod, cards, aside }: ModFacts): Answer | null {
  const mods = cards.filter((c) => c.type === "mod"), broken = mods.find((c) => !!c.health || !!c.lint?.problems.some((p) => p.severity === "bad"));
  // a file that isn't there is said too, though the mod mostly shows without it
  const gone = (c: ModCard) => c.lint?.problems.find((p) => p.kind === "missing_file"), card = broken ?? mods.find(gone);
  if (!card) return null;
  return {
    say: stops([t("{mod} has a problem", { mod: mod.name }), broken ? cardLine(broken) : fileLine(gone(card)!)]),
    button: { label: t("View in Problems"), icon: "warn", run: () => go({ ...problemsRoute(aside ? "ignored" : card.view === "none" ? "no-fix" : "problems"), search: mod.name }), leaves: true },
  };
}

export function otherOutfit({ mod }: ModFacts): Answer | null {
  const outfit = modOutfit(mod);
  if (!outfit || !mod.character) return null;
  return {
    say: t("{mod} only shows while {character} wears {outfit} in the game", { mod: mod.name, character: mod.character, outfit: outfit.name }),
    button: { label: t("Change the outfit"), icon: "shirt", run: () => { go({ view: "library", character: mod.character! }); openDetails(mod); }, leaves: true },
  };
}

export function waitsForGame({ game, waits }: ModFacts): Answer | null {
  if (!waits) return null;
  return loadsItself(game)
    ? { say: t("{game} reads mods when it starts. Close it and press Play to see your changes", { game: gameName(game) }), button: { label: t("Close it and play"), icon: "refresh", run: () => void restartWithMods(game.id) } }
    : { say: t("{game} hasn't loaded your last changes yet. Press {key} in the game", { game: gameName(game), key: game.reloadKey }), button: { label: t("Load them now"), icon: "refresh", run: () => void reloadInGame(game) } };
}

export function notOnScreen({ mod, onScreen }: ModFacts): Answer | null {
  if (!onScreen?.length || !mod.character || onScreen.some((c) => same(c, mod.character))) return null;
  return { say: t("{character} isn't on screen in the game now. Put them in your team and switch to them", { character: mod.character }) };
}

export const OF_THE_MOD = [isOff, hiddenBy, hasProblem, otherOutfit, waitsForGame, notOnScreen];

export const answers = <F>(list: Array<(f: F) => Answer | null>, facts: F): Answer[] => list.map((why) => why(facts)).filter((a) => a !== null);

/** Nothing applies: what only the player can check, in the game. */
export function allFine({ game, mod }: ModFacts): string {
  const fine = t("gachamod finds nothing wrong with {mod}", { mod: mod.name }), who = mod.character;
  if (!game.running) return stops([fine, who ? t("Start the game with Play here, then look at {character} in their usual outfit", { character: who }) : t("Start the game with Play here, then look again")]);
  if (loadsItself(game) || !game.reloadKey) return stops([fine, who ? t("Close the game, press Play, then look at {character} in their usual outfit", { character: who }) : t("Close the game, press Play, then look again")]);
  return stops([fine, who ? t("Make sure {character} wears their usual outfit in the game, then press {key} in the game", { character: who, key: game.reloadKey }) : t("Press {key} in the game, then look again", { key: game.reloadKey })]);
}
