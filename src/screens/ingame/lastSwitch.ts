// The last thing the player switched in the menu over the game, for "Doesn't work" (OverlayReport.tsx): which mod and toggle
// it was, and how it went, as a line in gachamod.log beside what the backend writes about it. Owner: INGAME area.
import { errorEnglish, report, type GameId } from "../../lib/api";

export interface Switched { game: GameId; kind: "skin" | "toggle"; modId: string | null;
  /** The toggle, as `rowKey` names it. */
  row?: string }
let last: (Switched & { at: number }) | null = null;
export const lastSwitch = (game: GameId) => (last?.game === game ? last : null);

/** A line about a switch in gachamod.log, in English. */
export const logSwitch = (game: GameId, level: "info" | "warn", text: string) => void report.log([{ level, text: `${game}: F7, ${text}` }]).catch(() => {});

/** Run a switch and log it. `what`: whose it is and what to, `how`: what came of it, both in English. */
export async function noted<T>(s: Switched, what: string, run: () => Promise<T>, how: (r: T) => string): Promise<T> {
  last = { ...s, at: Date.now() };
  const from = performance.now();
  const line = (level: "info" | "warn", text: string) => logSwitch(s.game, level, `${what}: ${text} (${Math.round(performance.now() - from)} ms)`);
  try { const r = await run(); line("info", how(r)); return r; } catch (e) { line("warn", errorEnglish(e)); throw e; }
}

const two = (n: number) => String(n).padStart(2, "0");
/** As the log writes a time (logs.rs): local, to the second. */
const stamp = (ms: number) => { const d = new Date(ms); return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`; };

/** How many lines a report takes at most. */
const LINES = 20;
/** The lines of the log about this game from the switch on. The folder of the player's Windows account is left out. */
export function linesSince(log: string, game: GameId, at: number): string[] {
  const from = stamp(at);
  return log.split(/\r?\n/).filter((l) => l.slice(0, 19) >= from && /^(info|warn|error)\s+/.test(l.slice(20)) && new RegExp(`^${game}\\b`).test(l.slice(20).replace(/^\w+\s+/, "")))
    .slice(0, LINES).map((l) => l.replace(/[a-z]:([\\/])users\1[^\\/"]+/gi, "%USERPROFILE%"));
}
