// What a mod's own tile says is wrong with it, from the same cards as Mods > Problems: the worst thing, in the card's words. Pure.
// Owner: FIXES area.
import type { Route } from "../../lib/store";
import { oxford } from "../../lib/notes";
import { stops, t } from "../../lib/i18n";
import { MOD_CARD, problemsRoute } from "../library/problemsPlace";
import { notWorking, type Cards } from "./cards";
import { cardLine, troubleLine } from "./words";

/** `bad`: it doesn't show in the game. `warn`: it shows, but something about it is off. `word`: for the picture, null for only the sign.
 *  `to`: the card with what can be done. `quiet`: only the sign, without the sentence under the name and without one beside the character. A
 *  key can be shared by twenty mods that all look right. */
export interface Mark { tone: "bad" | "warn"; word: string | null; line: string; to: Route; quiet?: boolean }

const placeOf = (modId: string): Route => ({ ...problemsRoute(), section: MOD_CARD + modId });

/** What stands on each mod. Only what can be fixed or shows in the game: small things without a fix stay in the tab. */
export function marksOf(all: Cards): Map<string, Mark> {
  const out = new Map<string, Mark>(), put = (id: string, m: Mark) => { if (!out.has(id)) out.set(id, m); };
  // a mod that is off only says so when a game update broke it
  for (const c of [...all.fix, ...all.none]) if (c.type === "mod" && notWorking(c) && (c.on || c.health)) put(c.modId, { tone: "bad", word: t("Broken"), line: troubleLine(c), to: placeOf(c.modId) });
  for (const c of all.fix) {
    if (c.type !== "conflict" || !c.on) continue;
    const on = c.mods.filter((m) => m.mod?.enabled);
    for (const m of on) {
      const others = on.filter((x) => x.modId !== m.modId).map((x) => x.name);
      if (others.length) put(m.modId, { tone: "warn", word: t("Conflict"), line: stops([t("Changes the same parts as {mods}", { mods: oxford(others, 3) }), cardLine(c)]), to: problemsRoute("conflicts") });
    }
  }
  for (const c of all.fix) if (c.type === "mod" && c.on) put(c.modId, { tone: "warn", word: null, line: cardLine(c), to: placeOf(c.modId) });
  for (const c of all.fix) if (c.type === "keys" && c.on) for (const m of c.mods) if (m.mod?.enabled) put(m.modId, { tone: "warn", word: null, line: cardLine(c), to: problemsRoute("key-clashes"), quiet: true });
  return out;
}
