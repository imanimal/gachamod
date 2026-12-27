// A change of mods on its way into a running game that loads its mods itself (Silver Palace, Neverness to Everness; gacha-core
// paks.rs). The backend says when the game begins with it and, for Neverness, how long that takes: a new mod is read whole once in
// each run of the game, so a big one takes seconds. `switcher.shown` waits until it shows. Owner: INGAME area.
import { useEffect, useState } from "react";
import { background } from "./clickWait";
import { switcher, type GameId } from "./api";

/** What the backend needs is told in the title bar, once a game however many changes come (shell/Activity.tsx). */
export function tellSwitches(): () => void {
  const told = new Set<GameId>();
  const off = switcher.onSwitching(({ game, on }) => {
    if (!on || told.has(game)) return;
    told.add(game);
    background(() => void switcher.shown(game).catch(() => {}).finally(() => told.delete(game)));
  });
  return () => void off.then((f) => f());
}

/** The change under way in this game: how many seconds are left, null when nobody knows. False: none is. */
export function useGameSwitch(game: GameId): { left: number | null } | false {
  const [now, set] = useState<{ until: number | null } | null>(null);
  const [, tick] = useState(0);
  useEffect(() => {
    set(null);
    const off = switcher.onSwitching((p) => { if (p.game === game) set(p.on ? { until: p.ms === null ? null : performance.now() + p.ms } : null); });
    return () => void off.then((f) => f());
  }, [game]);
  useEffect(() => {
    if (!now?.until) return;
    const timer = window.setInterval(() => tick((n) => n + 1), 500);
    return () => window.clearInterval(timer);
  }, [now]);
  if (!now) return false;
  const left = now.until === null ? 0 : Math.ceil((now.until - performance.now()) / 1000);
  return { left: left > 0 ? left : null };
}
