// Which mods get a word about bans, one quiet line (owner, 2026-12-24 and 25: only for a genuine risk). Two kinds: a player wrote on the mod's
// own page that their account was banned with it, and the mod changes what the game's server counts. A question ("will I get banned?") or a
// guess is no report. Read again with work/build/tools/ban-reports.py and program-mods.py. Owner: BROWSE area.
import { t } from "./i18n";

const BANNED_WITH: ReadonlySet<number> = new Set([
  756981, // Silver Palace, Native PS5/4 Controller: 30 days, 2026-12-18
]);
const COUNTED: ReadonlySet<number> = new Set([
  749682, // Neverness, NTENoWanted: the wanted level stays at 0 while the server goes on counting
  752157, // Neverness, NTECarTaxi: drives by itself at top speed, and changes the odds of a job
]);
/** What a mod nobody looked at yet calls itself when it does the same. Only for one with a program: a skin can have any name. */
const NAMED = /\b(damage|god ?mode|one[- ]?(hit|punch|shot)|(infinite|unlimited|no) (stamina|energy|ammo|health|hp|money|gold|mana|cooldowns?|cd)|speed ?hack|teleport|auto[- ]?(farm|play|battle|combat|fight|pick|loot|fish)\w*|aimbot|cheats?|trainer|loot multiplier)\b|无限(体力|金币|能量)|秒杀|自动(战斗|拾取|钓鱼|刷)|瞬移|外挂/i;

export const hasBanReport = (modId: number): boolean => BANNED_WITH.has(modId);
/** The line for a mod, or null for nearly all of them. `program`: it brings a program or a script (ModEntry.code). */
export function banLine(m: { gbId: number | null | undefined; name: string; program: boolean }): string | null {
  if (m.gbId && hasBanReport(m.gbId)) return t("A player reported an account ban with this mod.");
  return (m.gbId && COUNTED.has(m.gbId)) || (m.program && NAMED.test(m.name)) ? t("Changes what the game's server counts, which can get an account banned.") : null;
}
