// What "Report" on a problem starts the feedback form with: which problem it is, in the words of the check, so the
// developer can look at the same mod. The player reads and changes it before anything is sent. Owner: FIXES area.
import type { ModEntry } from "../../lib/api";
import { t } from "../../lib/i18n";
import type { Card } from "./cards";

const page = (m?: ModEntry) => (m?.source ? ` (gamebanana.com/mods/${m.source.modId})` : "");

/** The facts are in English, for whoever reads the report. */
export function factsOf(c: Card): string[] {
  if (c.type === "conflict") return [`Conflict: ${c.mods.map((m) => m.name + page(m.mod)).join(" + ")}`, `Shared: ${(c.group.mods[0]?.parts ?? c.group.hashes).slice(0, 12).join(", ")}`];
  if (c.type === "keys") return [
    `Shared key ${c.clashes.map((x) => x.label).join(", ")}: ${c.mods.map((m) => m.name + page(m.mod)).join(" + ")}. Offered: ${c.act === "gate" ? "only while on screen" : c.act === "free" ? "a free key" : "change a key"}`,
    ...c.clashes.flatMap((x) => x.keys).slice(0, 12).map((k) => `${k.name}: [${k.section}] ${k.field} = ${k.value}, ${k.onScreen ? "only on screen" : "any time"}`),
    ...c.clashes.filter((x) => x.others.length).map((x) => `${x.label}: ${x.others.length} more wait until they're on screen`),
  ];
  return [
    `Problem: ${c.name}${page(c.mod)}`,
    ...(c.health ? [`Game update: ${c.health.status}. ${c.health.reasons.slice(0, 4).join(" ")}`] : []),
    ...(c.lint?.problems ?? []).slice(0, 8).map((p) => `${p.kind}: ${p.detail}`),
  ];
}
export const reportOf = (c: Card): string => `${t("This is wrong or isn't a problem:")}\n${factsOf(c).join("\n")}\n\n`;
